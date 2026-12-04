use std::collections::BTreeMap;

use crate::ainb::Ainb;
use crate::byml::Node;
use crate::difficulty::gate_plan::Change;
use crate::difficulty::gate_scan::{self, Maps, NAME_PROP};
use crate::error::{Error, Res};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const BOOL: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rewire {
    pub gate: &'static str,
    pub module: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    pub ins: &'static [&'static str],
    pub outs: &'static [&'static str],
    pub like: &'static str,
    pub only_all: bool,
}

pub const REWIRES: &[Rewire] = &[
    Rewire {
        gate: "InsideGanonCastle/InsideGanonCastle_Level_Room_22_Prefab_f5f8",
        module: "Logic/InsideGanonCastle_Level_Room_22_Prefab_f5f8.logic.module.ainb",
        from: "ActorLogicSimpleEnemy",
        to: "ActorLogicSimpleActor",
        ins: &["RequestPartyMemberClient"],
        outs: &["IsBattle", "IsNotBattle"],
        like: "Logic/InsideGanonCastle_Level_Room_20_Prefab_d2ed.logic.module.ainb",
        only_all: false,
    },
    Rewire {
        gate: "GerudoTrainingGround/GerudoTrainingGround_Level_Room_01_Prefab_dd8b",
        module: "Logic/GerudoTrainingGround_Level_Room_01_Prefab_dd8b.logic.module.ainb",
        from: "ActorLogicSimpleEnemy",
        to: "ActorLogicSimpleActor",
        ins: &["RequestPartyMemberClient"],
        outs: &["IsBattle", "IsNotBattle"],
        like: "Logic/GerudoTrainingGround_Level_Room_07_Prefab_13f4.logic.module.ainb",
        only_all: true,
    },
    Rewire {
        gate: "DesertColossus_Adult/HidingHole_Level_Hole_34_Prefab_05de",
        module: "Logic/HidingHole_Level_Hole_34_Prefab_05de.logic.module.ainb",
        from: "ActorLogicSimpleEnemy",
        to: "ActorLogicSimpleActor",
        ins: &["RequestPartyMemberClient"],
        outs: &["IsBattle", "IsNotBattle"],
        like: "Logic/GerudoTrainingGround_Level_Room_07_Prefab_13f4.logic.module.ainb",
        only_all: true,
    },
    Rewire {
        gate: "DesertColossus_Child/HidingHole_Level_Hole_34_Prefab_05de",
        module: "Logic/HidingHole_Level_Hole_34_Prefab_05de.logic.module.ainb",
        from: "ActorLogicSimpleEnemy",
        to: "ActorLogicSimpleActor",
        ins: &["RequestPartyMemberClient"],
        outs: &["IsBattle", "IsNotBattle"],
        like: "Logic/GerudoTrainingGround_Level_Room_07_Prefab_13f4.logic.module.ainb",
        only_all: true,
    },
    Rewire {
        gate: "InsideGanonCastle/InsideGanonCastle_Level_Room_24_Prefab_6066",
        module: "Logic/InsideGanonCastle_Level_Room_24_Prefab_6066.logic.module.ainb",
        from: "ActorLogicSimpleEnemy",
        to: "ActorLogicSimpleActor",
        ins: &["RequestPartyMemberClient"],
        outs: &["IsBattle", "IsNotBattle"],
        like: "Logic/GerudoTrainingGround_Level_Room_07_Prefab_13f4.logic.module.ainb",
        only_all: true,
    },
];

pub fn of(gate: &str) -> Option<&'static Rewire> {
    REWIRES.iter().find(|r| r.gate == gate)
}

pub fn covers(gate: &str, node: &str, all: bool) -> bool {
    of(gate).is_some_and(|r| r.from == node && (all || !r.only_all))
}

pub fn retype(a: &mut Ainb, r: &Rewire, names: &[String]) -> Res<()> {
    for n in names {
        let hits: Vec<usize> = (0..a.els.len()).filter(|&i| a.prop_str(i, NAME_PROP) == Some(n.as_str())).collect();
        let [i] = hits.as_slice() else {
            return Err(Error::Msg(format!("enemy randomizer: {} has {} nodes named {n}", r.module, hits.len())));
        };
        if a.el_name(*i) == r.to {
            continue;
        }
        if a.el_name(*i) != r.from {
            return Err(Error::Msg(format!("enemy randomizer: {n} in {} is a {}, not a {}", r.module, a.el_name(*i), r.from)));
        }
        a.set_class(*i, r.to)?;
        for x in r.ins {
            a.drop_input(*i, BOOL, x)?;
        }
        for x in r.outs {
            a.drop_output(*i, BOOL, x)?;
        }
    }
    Ok(())
}

pub fn bytes(raw: &[u8], r: &Rewire, names: &[String]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    retype(&mut a, r, names)?;
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || !crate::ainb::audit(&back).is_empty() {
        return Err(Error::Msg(format!("enemy randomizer: the rewired {} does not read back", r.module)));
    }
    Ok(out)
}

pub fn hash(n: Option<&Node>) -> Option<u64> {
    match n {
        Some(Node::U64(x)) => Some(*x),
        Some(Node::I64(x)) => Some(*x as u64),
        _ => None,
    }
}

pub fn ids(m: &Maps, map: &str, gate: &str) -> BTreeMap<u64, String> {
    let mut out: BTreeMap<u64, String> = BTreeMap::new();
    for g in m.groups.get(map).map(|v| v.as_slice()).unwrap_or(&[]) {
        let logic: &str = g.get("Logic").and_then(|l| l.as_str()).unwrap_or("");
        if format!("{map}/{}", gate_scan::short(logic)) != gate {
            continue;
        }
        for x in g.get("References").and_then(|l| l.as_arr()).unwrap_or(&[]) {
            if let (Some(h), Some(id)) = (hash(x.get("Reference")), x.get("Id").and_then(|i| i.as_str())) {
                out.insert(h, id.to_string());
            }
        }
    }
    out
}

pub fn made(rf: &mut Romfs, have: Have, m: &Maps, changes: &[Change]) -> Res<Vec<Out>> {
    let mut out: Vec<Out> = Vec::new();
    for (i, r) in REWIRES.iter().enumerate() {
        if REWIRES[..i].iter().any(|x| x.module == r.module) {
            continue;
        }
        let mut names: Vec<String> = Vec::new();
        for x in REWIRES.iter().filter(|x| x.module == r.module) {
            for c in changes.iter().filter(|c| c.gate == x.gate) {
                let by: BTreeMap<u64, String> = ids(m, &c.map, x.gate);
                let n: String = by.get(&c.hash).cloned().ok_or_else(|| Error::Msg(format!("enemy randomizer: {} names no enemy {:x}", x.gate, c.hash)))?;
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        if names.is_empty() {
            continue;
        }
        let raw: Vec<u8> = match have(r.module) {
            Some(b) => b,
            None => rf.read(r.module)?,
        };
        let new: Vec<u8> = bytes(&raw, r, &names)?;
        out.push(Out { path: r.module.to_string(), old: raw.len(), new: new.len(), z: new });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::gate_data;
    use crate::difficulty::gate_plan as gp;

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn node_of(a: &Ainb, n: &str) -> usize {
        (0..a.els.len()).find(|&i| a.prop_str(i, NAME_PROP) == Some(n)).unwrap()
    }

    fn shape(a: &Ainb, i: usize) -> (String, Vec<String>, Vec<(String, bool)>, Vec<Option<(i16, i16, u32)>>) {
        let ins: Vec<Option<(i16, i16, u32)>> = a.input_ids(i, BOOL).into_iter().map(|g| a.input(BOOL, g).map(|x| (x.src, x.plug, x.flags))).collect();
        (a.el_name(i).to_string(), a.in_names(i, BOOL), a.out_names(i, BOOL), ins)
    }

    #[test]
    fn every_rewire_row_names_a_reviewed_gate_whose_counted_enemies_sit_on_its_old_class() {
        let gates: Vec<gate_data::Gate> = gate_data::catalog().unwrap();
        for r in REWIRES {
            let g: &gate_data::Gate = gates.iter().find(|g| g.id == r.gate).unwrap();
            assert!(g.foes.iter().filter(|f| f.counted).all(|f| f.node == r.from || f.node == r.to), "{}", r.gate);
            assert_eq!(r.module, format!("{}/{}.logic.module.ainb", gate_scan::LOGIC_DIR, r.gate.rsplit('/').next().unwrap()));
            assert!(covers(r.gate, r.from, true) && !covers(r.gate, r.to, true) && covers(r.gate, r.from, false) == !r.only_all);
        }
        let r24: &str = "InsideGanonCastle/InsideGanonCastle_Level_Room_24_Prefab_6066";
        assert!(covers(r24, "ActorLogicSimpleEnemy", true) && !covers(r24, "ActorLogicSimpleEnemy", false));
    }

    #[test]
    fn room_22s_changed_guards_get_room_20s_node_and_nothing_else_in_the_module_changes() {
        let Some(rf) = real() else { return };
        let r: &Rewire = &REWIRES[0];
        let raw: Vec<u8> = rf.read(r.module).unwrap();
        let was: Ainb = Ainb::parse(&raw).unwrap();
        assert!(was.exb.is_none());
        let like: Ainb = Ainb::parse(&rf.read(r.like).unwrap()).unwrap();
        let model: Vec<usize> = like.find_els(r.to);
        let dino: usize = *model.iter().find(|&&i| like.prop_str(i, NAME_PROP).is_some_and(|n| n.starts_with("Enemy_"))).unwrap();
        let guards: Vec<String> = was.find_els(r.from).iter().map(|&i| was.prop_str(i, NAME_PROP).unwrap().to_string()).collect();
        assert_eq!(guards.len(), 2, "{guards:?}");
        for pick in [vec![guards[0].clone()], vec![guards[1].clone()], guards.clone()] {
            let out: Vec<u8> = bytes(&raw, r, &pick).unwrap();
            let now: Ainb = Ainb::parse(&out).unwrap();
            assert_eq!(now.els.len(), was.els.len());
            assert_eq!(now.multi, was.multi);
            for i in 0..was.els.len() {
                let n: Option<&str> = was.prop_str(i, NAME_PROP);
                if n.is_some_and(|n| pick.iter().any(|p| p == n)) {
                    let (c, ins, outs, links): (String, Vec<String>, Vec<(String, bool)>, Vec<Option<(i16, i16, u32)>>) = shape(&now, i);
                    let (lc, lins, louts, llinks): (String, Vec<String>, Vec<(String, bool)>, Vec<Option<(i16, i16, u32)>>) = shape(&like, dino);
                    assert_eq!((c.as_str(), &ins, &outs), (lc.as_str(), &lins, &louts), "{n:?}");
                    assert_eq!(now.el_hash(i), like.el_hash(dino));
                    let (_, _, _, old): (String, Vec<String>, Vec<(String, bool)>, Vec<Option<(i16, i16, u32)>>) = shape(&was, i);
                    let kept: Vec<Option<(i16, i16, u32)>> = old.iter().zip(was.in_names(i, BOOL)).filter(|(_, nm)| !r.ins.contains(&nm.as_str())).map(|(x, _)| *x).collect();
                    assert_eq!(links, kept);
                    assert_eq!(links.iter().map(|x| x.map(|y| y.2)).collect::<Vec<Option<u32>>>(), llinks.iter().map(|x| x.map(|y| y.2)).collect::<Vec<Option<u32>>>());
                    assert_eq!(now.params[i].plugs, was.params[i].plugs);
                    assert_eq!(now.prop_str(i, NAME_PROP), n);
                } else {
                    assert_eq!(shape(&now, i), shape(&was, i), "element {i}");
                    assert_eq!(now.els[i][..0x14], was.els[i][..0x14], "element {i}");
                    assert_eq!(now.params[i].plugs, was.params[i].plugs, "element {i}");
                }
                for k in 0..6 {
                    assert_eq!(now.refs_to(i, k), was.refs_to(i, k), "element {i} type {k}");
                }
            }
            assert_eq!(bytes(&out, r, &pick).unwrap(), out, "a second rewire changes nothing");
            println!("{pick:?}: {} -> {} bytes", raw.len(), out.len());
        }
        let mut a: Ainb = was.clone();
        let g: usize = node_of(&a, &guards[0]);
        assert!(a.drop_output(g, BOOL, "Dead").is_err(), "the read output stays");
        assert!(a.drop_input(g, BOOL, "Logic_Create").is_err(), "a linked input stays");
    }

    #[test]
    fn a_build_without_changes_in_room_22_leaves_its_module_alone_and_one_with_them_rewires_only_the_changed_guards() {
        let Some(mut rf) = real() else { return };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let m: Maps = gate_scan::maps(&mut rf).unwrap();
        let r: &Rewire = &REWIRES[0];
        let g: gate_data::Gate = gate_data::catalog().unwrap().into_iter().find(|g| g.id == r.gate).unwrap();
        let by: BTreeMap<u64, String> = ids(&m, &g.map, r.gate);
        let other: Change = Change { gate: "Elsewhere/Room".to_string(), map: g.map.clone(), room: g.room, hash: 1, from: "Enemy_Stalfos".to_string(), to: "Enemy_Wolfos".to_string() };
        assert!(made(&mut rf, &none, &m, &[]).unwrap().is_empty());
        assert!(made(&mut rf, &none, &m, &[other]).unwrap().is_empty());
        let f: &gate_data::Foe = g.foes.iter().find(|f| f.counted).unwrap();
        let one: Change = Change { gate: g.id.clone(), map: g.map.clone(), room: g.room, hash: f.hash, from: f.kind.clone(), to: "Enemy_Wolfos".to_string() };
        let outs: Vec<Out> = made(&mut rf, &none, &m, &[one]).unwrap();
        assert_eq!(outs.len(), 1);
        let a: Ainb = Ainb::parse(&outs[0].z).unwrap();
        let name: &String = by.get(&f.hash).unwrap();
        assert_eq!(a.el_name(node_of(&a, name)), r.to);
        assert_eq!(a.find_els(r.from).len(), 1);
        assert_eq!(a.find_els(r.to).len(), 1);
        let staged: Vec<u8> = outs[0].z.clone();
        let have = move |p: &str| -> Option<Vec<u8>> { (p == REWIRES[0].module).then(|| staged.clone()) };
        let again: Change = Change { gate: g.id.clone(), map: g.map.clone(), room: g.room, hash: f.hash, from: f.kind.clone(), to: "Enemy_Wolfos".to_string() };
        assert_eq!(made(&mut rf, &have, &m, &[again]).unwrap()[0].z, outs[0].z, "a second patch changes nothing");
        let bad: Change = Change { gate: g.id.clone(), map: g.map.clone(), room: g.room, hash: 7, from: f.kind.clone(), to: "Enemy_Wolfos".to_string() };
        assert!(made(&mut rf, &none, &m, &[bad]).is_err());
    }

    #[test]
    fn a_node_already_of_the_new_class_is_left_alone_and_any_other_class_is_refused() {
        let Some(rf) = real() else { return };
        for r in REWIRES {
            let was: Ainb = Ainb::parse(&rf.read(r.module).unwrap()).unwrap();
            let like: Ainb = Ainb::parse(&rf.read(r.like).unwrap()).unwrap();
            let name: String = like.prop_str(like.find_els(r.to)[0], NAME_PROP).unwrap().to_string();
            let mut a: Ainb = like.clone();
            retype(&mut a, r, std::slice::from_ref(&name)).unwrap();
            assert_eq!(a.write().unwrap(), like.write().unwrap(), "{}", r.gate);
            let odd: Rewire = Rewire { from: "Nothing", to: "Nowhere", ..*r };
            assert!(retype(&mut was.clone(), &odd, &all_names(&was, r.from)).is_err(), "{}", r.gate);
        }
    }

    fn all_names(a: &Ainb, class: &str) -> Vec<String> {
        a.find_els(class).iter().map(|&i| a.prop_str(i, NAME_PROP).unwrap().to_string()).collect()
    }

    const COLOSSUS: &str = "DesertColossus_";
    const THRONES: &str = "InsideGanonCastle_Level_Room_24_Prefab_6066";

    #[test]
    fn two_ages_changing_one_shared_module_make_one_file_with_every_changed_guard_once() {
        let Some(mut rf) = real() else { return };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let m: Maps = gate_scan::maps(&mut rf).unwrap();
        let gates: Vec<gate_data::Gate> = gate_data::catalog().unwrap();
        let rows: Vec<&Rewire> = REWIRES.iter().filter(|r| r.gate.starts_with(COLOSSUS)).collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].module, rows[1].module);
        let adult: &gate_data::Gate = gates.iter().find(|g| g.id == rows[0].gate).unwrap();
        let child: &gate_data::Gate = gates.iter().find(|g| g.id == rows[1].gate).unwrap();
        let by_a: BTreeMap<u64, String> = ids(&m, &adult.map, rows[0].gate);
        let by_c: BTreeMap<u64, String> = ids(&m, &child.map, rows[1].gate);
        fn skulls<'a>(g: &'a gate_data::Gate, from: &str) -> Vec<&'a gate_data::Foe> {
            g.foes.iter().filter(|f| f.node == from).collect()
        }
        let from: &str = rows[0].from;
        assert_eq!((skulls(adult, from).len(), skulls(child, from).len()), (5, 5));
        let change = |g: &gate_data::Gate, f: &gate_data::Foe| -> Change { Change { gate: g.id.clone(), map: g.map.clone(), room: g.room, hash: f.hash, from: f.kind.clone(), to: "Enemy_TorchSlug".to_string() } };
        let a0: &gate_data::Foe = skulls(adult, from)[0];
        let same: &gate_data::Foe = skulls(child, from).into_iter().find(|f| by_c[&f.hash] == by_a[&a0.hash]).unwrap();
        let other: &gate_data::Foe = skulls(child, from).into_iter().find(|f| by_c[&f.hash] != by_a[&a0.hash]).unwrap();
        let raw: Vec<u8> = rf.read(rows[0].module).unwrap();
        let was: Ainb = Ainb::parse(&raw).unwrap();
        assert_eq!(was.find_els(rows[0].from).len(), 5, "the module holds five guards for both ages");
        let one: Vec<Out> = made(&mut rf, &none, &m, &[change(adult, a0), change(child, same)]).unwrap();
        assert_eq!(one.len(), 1);
        let a: Ainb = Ainb::parse(&one[0].z).unwrap();
        assert_eq!((a.find_els(rows[0].from).len(), a.find_els(rows[0].to).len()), (4, 2));
        let two: Vec<Out> = made(&mut rf, &none, &m, &[change(adult, a0), change(child, other)]).unwrap();
        assert_eq!(two.len(), 1);
        let b: Ainb = Ainb::parse(&two[0].z).unwrap();
        assert_eq!(b.find_els(rows[0].to).len(), 3);
        assert_eq!(b.find_els(rows[0].from).len(), 3);
        let all: Vec<Change> = skulls(adult, from).into_iter().map(|f| change(adult, f)).chain(skulls(child, from).into_iter().map(|f| change(child, f))).collect();
        let every: Vec<Out> = made(&mut rf, &none, &m, &all).unwrap();
        assert_eq!(every.len(), 1);
        let c: Ainb = Ainb::parse(&every[0].z).unwrap();
        assert_eq!((c.find_els(rows[0].from).len(), c.find_els(rows[0].to).len()), (0, 6));
        assert!(crate::ainb::audit(&c).is_empty());
    }

    #[test]
    fn rows_of_one_module_agree_and_a_row_that_is_not_the_precedent_applies_in_all_kinds_only() {
        for r in REWIRES {
            let first: &Rewire = REWIRES.iter().find(|x| x.module == r.module).unwrap();
            assert_eq!((first.from, first.to, first.ins, first.outs, first.like, first.only_all), (r.from, r.to, r.ins, r.outs, r.like, r.only_all), "{}", r.gate);
        }
        assert!(!REWIRES[0].only_all, "the precedent is kept as it was");
        assert!(REWIRES[1..].iter().all(|r| r.only_all));
        assert_eq!(REWIRES.len(), 5);
    }

    #[test]
    fn every_new_row_rewires_only_unread_outputs_and_every_reader_of_a_guard_still_resolves() {
        let Some(rf) = real() else { return };
        for r in REWIRES.iter().filter(|r| r.only_all) {
            let raw: Vec<u8> = rf.read(r.module).unwrap();
            let was: Ainb = Ainb::parse(&raw).unwrap();
            assert!(was.exb.is_none(), "{}", r.gate);
            let like: Ainb = Ainb::parse(&rf.read(r.like).unwrap()).unwrap();
            let model: usize = like.find_els(r.to)[0];
            let guards: Vec<String> = all_names(&was, r.from);
            assert!(!guards.is_empty(), "{}", r.gate);
            let want: Vec<(String, bool)> = like.out_names(model, BOOL);
            for &i in &was.find_els(r.from) {
                for x in was.readers(i) {
                    assert!(want.iter().any(|w| w.0 == x.out), "{} reads {} of a guard, which {} lacks", r.gate, x.out, r.to);
                }
                assert!(was.dropped_links(i).is_empty());
            }
            let mut picks: Vec<Vec<String>> = guards.iter().map(|g| vec![g.clone()]).collect();
            picks.push(guards.clone());
            for pick in picks {
                let out: Vec<u8> = bytes(&raw, r, &pick).unwrap();
                let now: Ainb = Ainb::parse(&out).unwrap();
                assert_eq!(now.els.len(), was.els.len());
                let picked: Vec<usize> = (0..was.els.len()).filter(|&i| was.prop_str(i, NAME_PROP).is_some_and(|n| pick.iter().any(|p| p == n))).collect();
                assert_eq!(now.multi.len(), was.multi.len());
                for (x, y) in now.multi.chunks(8).zip(was.multi.chunks(8)) {
                    let n: i16 = i16::from_le_bytes([x[0], x[1]]);
                    assert!(x[..2] == y[..2] && x[4..] == y[4..] && (x[2..4] == y[2..4] || (n >= 0 && picked.contains(&(n as usize)))), "{}: a multi entry changed beyond the rewired guard's output numbers", r.gate);
                }
                assert!(crate::ainb::audit(&now).is_empty());
                assert_eq!(now.write().unwrap(), out);
                let mask = |links: Vec<Option<(i16, i16, u32)>>| -> Vec<Option<(i16, i16, u32)>> { links.into_iter().map(|l| l.map(|(s, p, f)| if s >= 0 && picked.contains(&(s as usize)) { (s, 0, f) } else { (s, p, f) })).collect() };
                for i in 0..was.els.len() {
                    let n: Option<&str> = was.prop_str(i, NAME_PROP);
                    if n.is_some_and(|n| pick.iter().any(|p| p == n)) {
                        assert_eq!(now.el_name(i), r.to);
                        let names: Vec<String> = now.out_names(i, BOOL).into_iter().map(|x| x.0).collect();
                        assert_eq!(names, want.iter().map(|x| x.0.clone()).collect::<Vec<String>>());
                        let old: Vec<(String, bool)> = was.out_names(i, BOOL);
                        assert!(now.out_names(i, BOOL).iter().all(|x| old.iter().find(|o| o.0 == x.0).is_some_and(|o| o.1 == x.1)), "{} {n:?}: a kept output lost or gained its read bit", r.gate);
                        assert_eq!(now.in_names(i, BOOL), like.in_names(model, BOOL));
                        assert!(now.dropped_links(i).is_empty(), "{} {n:?}: {:?}", r.gate, now.dropped_links(i));
                        let a: Vec<(usize, usize, String)> = was.readers(i).into_iter().map(|x| (x.node, x.k, x.out)).collect();
                        let b: Vec<(usize, usize, String)> = now.readers(i).into_iter().map(|x| (x.node, x.k, x.out)).collect();
                        assert_eq!(a, b, "{} {n:?}: the readers of the guard changed", r.gate);
                        assert!(!b.is_empty(), "{} {n:?}: nothing reads the guard", r.gate);
                    } else {
                        let (c, ins, outs, links): (String, Vec<String>, Vec<(String, bool)>, Vec<Option<(i16, i16, u32)>>) = shape(&now, i);
                        let (wc, wins, wouts, wlinks): (String, Vec<String>, Vec<(String, bool)>, Vec<Option<(i16, i16, u32)>>) = shape(&was, i);
                        assert_eq!((c, ins, outs, mask(links)), (wc, wins, wouts, mask(wlinks)), "{} element {i}", r.gate);
                        assert_eq!(now.els[i][..0x14], was.els[i][..0x14]);
                    }
                    for k in 0..6 {
                        assert_eq!(now.refs_to(i, k).len(), was.refs_to(i, k).len(), "{} element {i} type {k}", r.gate);
                    }
                }
                assert_eq!(bytes(&out, r, &pick).unwrap(), out, "a second rewire changes nothing");
                println!("{} {pick:?}: {} -> {} bytes", r.gate, raw.len(), out.len());
            }
        }
    }

    #[test]
    fn a_new_row_opens_its_room_in_all_kinds_only_and_a_build_rewires_the_changed_guards() {
        let Some(mut rf) = real() else { return };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let m: Maps = gate_scan::maps(&mut rf).unwrap();
        let gates: Vec<gate_data::Gate> = gate_data::catalog().unwrap();
        let rules: Vec<gate_data::Rule> = gate_data::rules().unwrap();
        for r in REWIRES.iter().filter(|r| r.only_all) {
            let g: &gate_data::Gate = gates.iter().find(|g| g.id == r.gate).unwrap();
            assert!(g.foes.iter().filter(|f| gp::waits_on(g, f)).all(|f| f.node == r.from || f.node == r.to), "{}", g.id);
            assert!(!gp::safe_in(g, false) && gp::safe_in(g, true), "{}", g.id);
            assert!(gp::room_in(g, &rules, false).is_err(), "{}: the old modes keep the room shut", g.id);
            assert!(gp::room_in(g, &rules, true).is_ok(), "{}: All kinds opens it", g.id);
            for i in 0..50 {
                let old: Vec<Change> = gp::plan_in(&gates, &rules, &format!("old{i}"), 100, false);
                assert!(old.iter().all(|c| c.gate != r.gate), "{}", r.gate);
            }
        }
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for i in 0..200 {
            for c in gp::plan_in(&gates, &rules, &format!("seed{i}"), 100, true) {
                if REWIRES.iter().any(|r| r.gate == c.gate && r.only_all) {
                    *seen.entry(c.gate.clone()).or_insert(0) += 1;
                }
            }
        }
        println!("200 All seeds at share 100: {seen:?}");
        for r in REWIRES.iter().filter(|r| r.only_all) {
            let g: &gate_data::Gate = gates.iter().find(|g| g.id == r.gate).unwrap();
            if r.gate.starts_with(COLOSSUS) || r.gate.ends_with(THRONES) {
                assert!(g.foes.iter().all(|f| f.all.is_empty()) && !seen.contains_key(r.gate), "{}: a kind now fits its crawl space, the room changes", r.gate);
            } else if crate::difficulty::enemy_data::data().unwrap().guards_can_be_swapped(r.gate) {
                assert!(seen.get(r.gate).is_some_and(|n| *n > 0), "{} never changes in All kinds", r.gate);
            } else {
                assert!(!seen.contains_key(r.gate), "{} changes although its guards may not be swapped", r.gate);
            }
        }
        let r: &Rewire = &REWIRES[1];
        let g: &gate_data::Gate = gates.iter().find(|g| g.id == r.gate).unwrap();
        let by: BTreeMap<u64, String> = ids(&m, &g.map, r.gate);
        let one: Vec<Change> = g.foes.iter().take(2).map(|f| Change { gate: g.id.clone(), map: g.map.clone(), room: g.room, hash: f.hash, from: f.kind.clone(), to: "Enemy_TorchSlug".to_string() }).collect();
        let outs: Vec<Out> = made(&mut rf, &none, &m, &one).unwrap();
        assert_eq!(outs.len(), 1);
        assert_eq!(outs[0].path, r.module);
        let a: Ainb = Ainb::parse(&outs[0].z).unwrap();
        for c in &one {
            assert_eq!(a.el_name(node_of(&a, by.get(&c.hash).unwrap())), r.to);
        }
        assert_eq!(a.find_els(r.to).len(), 2);
        assert_eq!(a.find_els(r.from).len(), 2);
    }
}
