use std::path::Path as P;

use crate::ainb::{audit, Ainb, Input};
use crate::bfevfl::{idx, Bf};
use crate::enemy_rando::plan::Pick as Pk;
use crate::error::{Error as E, Res};
use crate::flow_extra::{edit_bytes, How, Op};
use crate::murmur::murmur3_32 as m32;
use crate::open_world::{WATER_FILE, WATER_FLOW};
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;
use crate::staging::Out as Ot;

const BOOL: usize = 1;
const IN_BOOL: usize = 16;
const OUT_BOOL: usize = 4;
const SIMPLE: &str = "ActorLogicSimpleActor";
const FLAG_USED: u32 = 2 << 30;

const KEEP_INS: [&str; 3] = ["Logic_Create", "Logic_Delete", "RespawnTrigger"];

const OCTO_LOGIC: &str = "Logic/Enemy_MiddleBoss_BigOcto_Prefab_076e.logic.module.ainb";
const OCTO_NODE: &str = "ActorLogicEnemyMiddleBossBigOcto";
const OCTO_CUTS: [(&str, &str, &str); 3] = [("Event395", "Event93", "Event388"), ("Event398", "Event79", "Event390"), ("Event390", "Event70", "Event391")];

struct Rule {
    ainb: &'static str,
    node: &'static str,
    orig: &'static str,
    hashes: &'static [u64],
    ports: &'static [(i16, i16)],
    cut: &'static [i16],
}

const RULES: &[Rule] = &[
    Rule {
        ainb: "Logic/WaterTemple_Level_Room_22_Prefab_84cd.logic.module.ainb",
        node: "ActorLogicDarkLink",
        orig: "Enemy_MiddleBoss_DarkLink",
        hashes: &[0x4974_2020_72be_aec6],
        ports: &[(0, 0), (3, 0), (2, 1)],
        cut: &[],
    },
    Rule {
        ainb: OCTO_LOGIC,
        node: OCTO_NODE,
        orig: "Enemy_MiddleBoss_BigOcto",
        hashes: &[0xe86c_b93b_c02d_b550],
        ports: &[(2, 0)],
        cut: &[5, 6],
    },
];

fn remove_bool_in(a: &mut Ainb, i: usize, name: &str) -> Res<bool> {
    let Some(g) = a.find_in(i, BOOL, name) else {
        return Ok(false);
    };
    let o: usize = g * IN_BOOL;
    a.ins[BOOL].drain(o..o + IN_BOOL);
    a.params[i].ioe[BOOL][1] -= 1;
    for j in i + 1..a.params.len() {
        a.params[j].ioe[BOOL][0] -= 1;
    }
    Ok(true)
}

fn set_simple_outs(a: &mut Ainb, i: usize, dead_used: bool, alive_used: bool) {
    let b: usize = a.params[i].ioe[BOOL][2] as usize;
    let old_n: usize = a.params[i].ioe[BOOL][3] as usize;
    let dead: u32 = a.pool.add("Dead") | if dead_used { FLAG_USED } else { 0 };
    let alive: u32 = a.pool.add("Logic_Alive") | if alive_used { FLAG_USED } else { 0 };
    let mut rep: Vec<u8> = Vec::with_capacity(2 * OUT_BOOL);
    rep.extend_from_slice(&dead.to_le_bytes());
    rep.extend_from_slice(&alive.to_le_bytes());
    let o: usize = b * OUT_BOOL;
    a.outs[BOOL].splice(o..o + old_n * OUT_BOOL, rep);
    a.params[i].ioe[BOOL][3] = 2;
    let delta: i32 = 2 - old_n as i32;
    for j in i + 1..a.params.len() {
        let prev: i32 = a.params[j].ioe[BOOL][2] as i32;
        a.params[j].ioe[BOOL][2] = (prev + delta) as u32;
    }
}

fn simplify_el(a: &mut Ainb, i: usize, ports: &[(i16, i16)], cut: &[i16]) -> Res<()> {
    let target: i16 = i16::try_from(i).map_err(|_| E::Format("ainb: element index out of range"))?;
    if !cut.is_empty() {
        let mut to_cut: Vec<(usize, String)> = Vec::new();
        for j in 0..a.els.len() {
            for g in a.input_ids(j, BOOL) {
                let Some(x): Option<Input> = a.input(BOOL, g) else {
                    continue;
                };
                if x.src == target && cut.contains(&x.plug) {
                    to_cut.push((j, a.s(x.name).to_string()));
                }
            }
        }
        for (j, nm) in to_cut {
            let _ = a.force_bool(j, &nm, false)?;
        }
    }
    let drop_ins: Vec<String> = a
        .input_ids(i, BOOL)
        .into_iter()
        .filter_map(|g| a.input(BOOL, g).map(|x| a.s(x.name).to_string()))
        .filter(|nm| !KEEP_INS.contains(&nm.as_str()))
        .collect();
    for nm in drop_ins {
        let _ = a.force_bool(i, &nm, false)?;
        let _ = remove_bool_in(a, i, &nm)?;
    }
    let off: u32 = a.pool.add(SIMPLE);
    let h: u32 = m32(SIMPLE.as_bytes(), 0);
    a.els[i][8..12].copy_from_slice(&off.to_le_bytes());
    a.els[i][12..16].copy_from_slice(&h.to_le_bytes());
    let total: usize = a.ins[BOOL].len() / IN_BOOL;
    let mut dead_used: bool = false;
    let mut alive_used: bool = false;
    for g in 0..total {
        let Some(x): Option<Input> = a.input(BOOL, g) else {
            continue;
        };
        if x.src == target {
            let next: i16 = ports.iter().find(|&&(f, _)| f == x.plug).map(|&(_, t)| t).unwrap_or(0);
            let o: usize = g * IN_BOOL + 6;
            a.ins[BOOL][o..o + 2].copy_from_slice(&next.to_le_bytes());
            if next == 0 {
                dead_used = true;
            } else if next == 1 {
                alive_used = true;
            }
        }
    }
    set_simple_outs(a, i, dead_used, alive_used);
    Ok(())
}

fn rewrite_rule(raw: &[u8], r: &Rule) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let els: Vec<usize> = a.find_els(r.node);
    if els.is_empty() {
        return Err(E::Msg(format!("swap_miniboss: missing {} in {}", r.node, r.ainb)));
    }
    for i in els {
        simplify_el(&mut a, i, r.ports, r.cut)?;
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("swap_miniboss: {} audit: {}", r.ainb, bad.join(", "))));
    }
    a.write()
}

fn rule_active(picks: &[Pk], r: &Rule) -> bool {
    picks.iter().any(|p| {
        r.hashes.contains(&p.hash)
            && if p.from.is_empty() { p.to != r.orig } else { p.from != p.to }
    })
}

pub(crate) fn files() -> Vec<String> {
    RULES.iter().map(|r| r.ainb.to_string()).collect()
}

pub fn fix(rf: &mut Rf, have: Hv, picks: &[Pk]) -> Res<Vec<Ot>> {
    let mut outs: Vec<Ot> = Vec::new();
    for r in RULES {
        if rule_active(picks, r) && have(r.ainb).is_none() {
            let raw: Vec<u8> = rf.read(r.ainb)?;
            let edited: Vec<u8> = rewrite_rule(&raw, r)?;
            outs.push(Ot { path: r.ainb.to_string(), old: raw.len(), new: edited.len(), z: edited });
        }
    }
    Ok(outs)
}

fn skip_octo(raw: &[u8]) -> Res<Vec<u8>> {
    let b: Bf = Bf::parse(raw)?;
    let at = |n: &str| -> Res<u16> {
        let i: Option<usize> = b.flows.first().and_then(|f| f.events.iter().position(|e| e.name == n));
        idx(i.ok_or_else(|| E::Msg(format!("swap_miniboss: {WATER_FLOW} has no event {n}")))?)
    };
    let mut ops: Vec<Op> = Vec::new();
    for (e, old, new) in OCTO_CUTS {
        ops.push(Op { file: WATER_FLOW.to_string(), index: at(e)?.into(), event: e.to_string(), how: How::Next { old: at(old)?, new: at(new)? } });
    }
    edit_bytes(raw, &[], &ops)
}

pub(crate) fn stage_flow(rf: &mut Rf, late: &mut Vec<Ot>, work: &P) -> Res<()> {
    let Some(o) = late.iter().find(|o| o.path == OCTO_LOGIC) else {
        return Ok(());
    };
    if !Ainb::parse(&o.z)?.find_els(OCTO_NODE).is_empty() {
        return Ok(());
    }
    crate::story_skip::stage_late_file(rf, late, work, WATER_FILE, skip_octo)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap as Map;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::bfevfl::{Flow, Kind, Val};
    use crate::enemy_rando::data as ed;
    use crate::flow_extra::sim::{broken, run, sim, Scene};
    use crate::flow_sim::run::{Fin, Sim};
    use crate::romfs::Romfs;

    const NAVI_ENTRY: &str = "StoneOfWater_ElevatedFloor_NaviTalk";

    fn octo_pick(to: &str) -> Pk {
        let p: &ed::Placement = ed::data().unwrap().placement("e86cb93bc02db550").unwrap();
        Pk { id: p.id.clone(), map: p.map.clone(), hash: p.hash.unwrap(), from: p.kind.clone(), to: to.to_string() }
    }

    fn flow_of(rf: &mut Romfs, late: &[Ot]) -> Flow {
        let o: &Ot = late.iter().find(|o| o.path == WATER_FILE).unwrap();
        Bf::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap().flows.remove(0)
    }

    fn names_octo(f: &Flow, e: &Kind) -> bool {
        let who: bool = matches!(e, Kind::Action { actor, .. } | Kind::Switch { actor, .. } if f.actors[usize::from(*actor)].name.contains("BigOcto"));
        who || e.params().is_some_and(|c| c.items.iter().any(|(_, v)| matches!(v, Val::Str(s) if s.contains("BigOcto"))))
    }

    #[test]
    fn bug_the_clear_scene_after_big_octos_stand_in_dies_looks_for_big_octo() {
        let root: PB = ootrr_game::test_romfs::path();
        let Ok(mut rf) = Romfs::open(&root) else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let work: PB = PB::from("no-such-folder");
        let mut late: Vec<Ot> = Vec::new();
        crate::story_skip::stage_late(&mut rf, &mut late, &work, WATER_FLOW, crate::story_skip::patch_river_owl).unwrap();
        let before: Flow = flow_of(&mut rf, &late);
        let same: Vec<Ot> = fix(&mut rf, &none, &[octo_pick("Enemy_MiddleBoss_BigOcto")]).unwrap();
        late.extend(same);
        stage_flow(&mut rf, &mut late, &work).unwrap();
        assert!(flow_of(&mut rf, &late) == before, "Big Octo in his own place keeps his scene");
        let raw: Vec<u8> = rf.read(OCTO_LOGIC).unwrap();
        late.push(Ot { path: OCTO_LOGIC.to_string(), old: raw.len(), new: raw.len(), z: raw });
        stage_flow(&mut rf, &mut late, &work).unwrap();
        assert!(flow_of(&mut rf, &late) == before, "his logic node still stands, so he does too");
        late.pop();

        late.extend(fix(&mut rf, &none, &[octo_pick("Enemy_Wolfos")]).unwrap());
        stage_flow(&mut rf, &mut late, &work).unwrap();
        let f: Flow = flow_of(&mut rf, &late);
        let main: u16 = f.entries.iter().find(|e| e.name == NAVI_ENTRY).unwrap().main;
        let seen: Vec<&str> = f.reach([main]).into_iter().map(|i| f.events[usize::from(i)].name.as_str()).collect();
        println!("{seen:?}");
        let octo: Vec<&str> = f.events.iter().filter(|e| seen.contains(&e.name.as_str()) && names_octo(&f, &e.kind)).map(|e| e.name.as_str()).collect();
        assert!(octo.is_empty(), "the scene still uses Big Octo in {octo:?}");
        for n in ["Event139", "Event392", "Event396", "Event389"] {
            assert!(seen.contains(&n), "{n} is cut");
        }
        let moved: Vec<&str> = before.events.iter().zip(&f.events).filter(|(a, b)| a != b).map(|(a, _)| a.name.as_str()).collect();
        let mut want: Vec<&str> = OCTO_CUTS.iter().map(|c| c.0).collect();
        want.sort_by_key(|n| f.events.iter().position(|e| e.name == *n));
        assert_eq!(moved, want);
        let mut back: Flow = f.clone();
        back.events = before.events.clone();
        assert!(back == before, "only events change");
        assert!(stage_flow(&mut rf, &mut late, &work).is_err(), "a second patch is refused");

        let mut s: Sim = sim(&root, [(WATER_FLOW.to_string(), f)].into()).unwrap();
        let fins: Vec<Fin> = run(&mut s, &Scene { flow: WATER_FLOW.to_string(), entry: NAVI_ENTRY.to_string(), ..Scene::default() }).unwrap();
        assert!(!fins.is_empty() && broken(&fins) == 0);
        let req: Vec<String> = crate::required::list(&crate::slice::data::Data::load().unwrap());
        assert!(req.iter().any(|x| x == WATER_FILE), "missing {WATER_FILE}");
    }

    const MULTI: usize = 8;

    fn romfs() -> Option<Romfs> {
        let p: PB = PB::from(std::env::var("OOTRR_ROMFS").ok()?);
        Romfs::open(&p).ok()
    }

    #[test]
    fn every_miniboss_and_kind_logic_rule_rewrites_and_passes_audit() {
        let Some(rf) = romfs() else {
            return;
        };
        for r in RULES {
            let raw: Vec<u8> = rf.read(r.ainb).unwrap();
            let orig: Ainb = Ainb::parse(&raw).unwrap();
            assert!(audit(&orig).is_empty(), "{} orig audit", r.ainb);
            let targets: Vec<i16> = orig.find_els(r.node).into_iter().map(|i| i as i16).collect();
            for j in 0..orig.els.len() {
                for g in orig.input_ids(j, BOOL) {
                    let Some(x): Option<Input> = orig.input(BOOL, g) else {
                        continue;
                    };
                    if targets.contains(&x.src) {
                        assert!(
                            r.ports.iter().any(|&(f, t)| f == x.plug && (t == 0 || t == 1)) || r.cut.contains(&x.plug),
                            "{} unmapped direct port {}",
                            r.ainb,
                            x.plug
                        );
                    } else if x.src <= -100 {
                        let base: usize = (-100 - x.src) as usize;
                        let cnt: usize = x.plug.max(0) as usize;
                        for m in base..base + cnt {
                            let mo: usize = m * MULTI;
                            let msrc: i16 = i16::from_le_bytes([orig.multi[mo], orig.multi[mo + 1]]);
                            assert!(!targets.contains(&msrc), "{} a multi link reads {}", r.ainb, r.node);
                        }
                    }
                }
            }
            let edited: Vec<u8> = rewrite_rule(&raw, r).unwrap();
            let a: Ainb = Ainb::parse(&edited).unwrap();
            assert!(audit(&a).is_empty(), "{} edited audit", r.ainb);
            assert!(a.find_els(r.node).is_empty(), "{}", r.ainb);
            assert!(!a.find_els(SIMPLE).is_empty(), "{}", r.ainb);
            let total: usize = a.ins[BOOL].len() / IN_BOOL;
            for g in 0..total {
                let Some(x): Option<Input> = a.input(BOOL, g) else {
                    continue;
                };
                if targets.contains(&x.src) {
                    assert!(x.plug == 0 || x.plug == 1, "{} plug {}", r.ainb, x.plug);
                }
            }
        }
    }

    #[test]
    fn feat_swapped_enemies_keep_the_rooms_own_logic_except_dark_link_and_big_octo() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let all: Vec<Pk> = d
            .placements
            .iter()
            .filter_map(|p| Some(Pk { id: p.id.clone(), map: p.map.clone(), hash: p.hash?, from: p.kind.clone(), to: "Enemy_Wolfos".to_string() }))
            .collect();
        let got: Vec<String> = fix(&mut rf, &none, &all).unwrap().into_iter().map(|o| o.path).collect();
        assert_eq!(got, ["Logic/WaterTemple_Level_Room_22_Prefab_84cd.logic.module.ainb", "Logic/Enemy_MiddleBoss_BigOcto_Prefab_076e.logic.module.ainb"]);
    }

    #[test]
    fn fix_is_noop_when_nothing_swaps() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: &ed::Data = ed::data().unwrap();
        let by_h: Map<u64, &ed::Placement> = d.placements.iter().filter_map(|p| p.hash.map(|h| (h, p))).collect();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        assert!(fix(&mut rf, &none, &[]).unwrap().is_empty());
        let stay: Vec<Pk> = RULES
            .iter()
            .flat_map(|r| r.hashes.iter())
            .filter_map(|h| {
                let pl: &ed::Placement = by_h.get(h)?;
                Some(Pk {
                    id: pl.id.clone(),
                    map: pl.map.clone(),
                    hash: *h,
                    from: pl.kind.clone(),
                    to: pl.kind.clone(),
                })
            })
            .collect();
        assert!(fix(&mut rf, &none, &stay).unwrap().is_empty());
    }
}
