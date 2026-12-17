use crate::ainb::{audit, Ainb, Input};
use crate::enemy_rando::plan::Pick as Pk;
use crate::error::{Error as E, Res};
use crate::murmur::murmur3_32 as m32;
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;
use crate::staging::Out as Ot;

const BOOL: usize = 1;
const IN_BOOL: usize = 16;
const OUT_BOOL: usize = 4;
const SIMPLE: &str = "ActorLogicSimpleActor";
const FLAG_USED: u32 = 2 << 30;

const KEEP_INS: [&str; 3] = ["Logic_Create", "Logic_Delete", "RespawnTrigger"];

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
        ainb: "Logic/Enemy_MiddleBoss_BigOcto_Prefab_076e.logic.module.ainb",
        node: "ActorLogicEnemyMiddleBossBigOcto",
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap as Map;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::enemy_rando::data as ed;
    use crate::romfs::Romfs;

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
