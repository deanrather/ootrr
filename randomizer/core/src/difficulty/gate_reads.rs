use crate::ainb::Reader;

pub const DEAD: &str = "Dead";
pub const ALIVE: &str = "Logic_Alive";
pub const DELAY: &str = "IsDeadNotDelay";
pub const OR: &str = "OperateOR";

pub fn reads(rs: &[Reader]) -> Vec<String> {
    let mut out: Vec<String> = rs.iter().map(|r| r.out.clone()).collect();
    out.sort();
    out.dedup();
    out
}

pub fn safe_with(rs: &[Reader], class: &dyn Fn(usize) -> String) -> bool {
    rs.iter().all(|r| r.out == DEAD || r.out == ALIVE || (r.out == DELAY && class(r.node) == OR && rs.iter().any(|d| d.node == r.node && d.out == DEAD)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::Ainb;
    use crate::difficulty::gate_data::{self, Gate};
    use crate::difficulty::gate_plan;
    use crate::difficulty::gate_rewire;
    use crate::difficulty::gate_scan::{self, Maps, NAME_PROP, TYPED};
    use crate::romfs::Romfs;
    use std::collections::BTreeMap;

    fn r(node: usize, out: &str) -> Reader {
        Reader { node, k: 1, plug: 0, out: out.to_string() }
    }

    #[test]
    fn only_dead_and_alive_or_a_delay_read_next_to_the_same_dead_are_safe() {
        let kind = |c: &'static str| move |_: usize| -> String { c.to_string() };
        assert!(safe_with(&[], &kind("Probe")));
        assert!(safe_with(&[r(1, "Dead"), r(2, "Logic_Alive"), r(3, "Dead")], &kind("Probe")));
        assert!(safe_with(&[r(4, "Dead"), r(4, "IsDeadNotDelay")], &kind("OperateOR")));
        assert!(!safe_with(&[r(4, "IsDeadNotDelay")], &kind("OperateOR")), "the OR does not take the same node's Dead");
        assert!(!safe_with(&[r(4, "Dead"), r(5, "IsDeadNotDelay")], &kind("OperateOR")), "the Dead is read by another node");
        assert!(!safe_with(&[r(4, "Dead"), r(4, "IsDeadNotDelay")], &kind("OperateAND")), "the consumer is not an OR");
        for extra in ["IsBattle", "IsNotBattle", "IsSleep", "IsWaitState", "Anything"] {
            assert!(!safe_with(&[r(1, "Dead"), r(2, extra)], &kind("Probe")), "{extra}");
        }
        assert_eq!(reads(&[r(2, "Dead"), r(1, "Dead"), r(3, "IsBattle")]), vec!["Dead".to_string(), "IsBattle".to_string()]);
    }

    fn open() -> Option<Romfs> {
        let root: String = std::env::var("OOTRR_ROMFS").ok()?;
        Romfs::open(std::path::Path::new(&root)).ok()
    }

    fn module(g: &Gate) -> String {
        format!("{}/{}.logic.module.ainb", gate_scan::LOGIC_DIR, g.id.rsplit('/').next().unwrap())
    }

    fn verdicts(rf: &mut Romfs, m: &Maps, g: &Gate) -> Vec<(u64, String, Vec<String>, bool)> {
        let a: Ainb = Ainb::parse(&rf.read(&module(g)).unwrap()).unwrap();
        let ids: BTreeMap<u64, String> = gate_rewire::ids(m, &g.map, &g.id);
        let mut out: Vec<(u64, String, Vec<String>, bool)> = Vec::new();
        for f in g.foes.iter().filter(|f| f.node.starts_with(TYPED)) {
            let id: &String = ids.get(&f.hash).unwrap();
            let hits: Vec<usize> = (0..a.els.len()).filter(|&i| a.prop_str(i, NAME_PROP) == Some(id.as_str())).collect();
            assert_eq!(hits.len(), 1, "{} {id}", g.id);
            let rs: Vec<Reader> = a.readers(hits[0]);
            assert!(a.dropped_links(hits[0]).is_empty(), "{} {id}: a link into the node resolves to no named output: {:?}", g.id, a.dropped_links(hits[0]));
            for k in 0..6 {
                let mut plugs: Vec<usize> = rs.iter().filter(|x| x.k == k).map(|x| x.plug).collect();
                plugs.sort();
                plugs.dedup();
                assert_eq!(plugs, a.refs_to(hits[0], k), "{} {id}: the reader plugs of kind {k} differ from the plain references", g.id);
            }
            out.push((f.hash, f.node.clone(), reads(&rs), safe_with(&rs, &|n| a.el_name(n).to_string())));
        }
        out
    }

    #[test]
    fn the_rule_reads_the_real_modules_and_the_catalog_carries_exactly_what_it_finds() {
        let Some(mut rf) = open() else {
            return;
        };
        let m: Maps = gate_scan::maps(&mut rf).unwrap();
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let mut lines: Vec<String> = Vec::new();
        let mut safe_ids: Vec<String> = Vec::new();
        let mut unsafe_ids: Vec<String> = Vec::new();
        let found: Vec<&Gate> = gates.iter().filter(|g| !g.boss && g.foes.iter().any(|f| f.node.starts_with(TYPED)) && rf.has(&module(g)).unwrap()).collect();
        for g in found {
            let v: Vec<(u64, String, Vec<String>, bool)> = verdicts(&mut rf, &m, g);
            for (h, node, rd, ok) in &v {
                let f: &gate_data::Foe = g.foes.iter().find(|f| f.hash == *h).unwrap();
                assert_eq!((&f.reads, f.safe), (rd, *ok), "{} {h:x}: the shipped catalog differs from the module", g.id);
                lines.push(format!("{} {h:x} {node} reads {rd:?} safe {ok}", g.id));
            }
            if v.iter().all(|x| x.3) {
                safe_ids.push(g.id.clone());
            } else {
                unsafe_ids.push(g.id.clone());
            }
        }
        println!("{}", lines.join("\n"));
        println!("modules where every typed enemy is safe: {}; with at least one not safe: {}", safe_ids.len(), unsafe_ids.len());
        for tail in ["Prefab_95d1", "Prefab_3238", "Prefab_2671", "Prefab_ff08", "Prefab_6cf3", "RoyalFamilyTomb_Common_eea8", "Prefab_dd4b", "Prefab_c5fb"] {
            assert!(safe_ids.iter().any(|i| i.ends_with(tail)), "{tail} is not safe");
        }
        let grotto: Vec<&String> = unsafe_ids.iter().filter(|i| i.ends_with("HidingHole_Level_Hole_05_Prefab_2926")).collect();
        assert_eq!(grotto.len(), 2, "{unsafe_ids:?}");
        assert!(!safe_ids.iter().any(|i| i.ends_with("Prefab_2926")));
        let keese: &Gate = gates.iter().find(|g| g.id.ends_with("Prefab_95d1")).unwrap();
        assert!(keese.foes.iter().any(|f| f.node == "ActorLogicEnemyKeese" && f.safe), "a Keese node is safe");
    }

    #[test]
    fn every_typed_enemy_a_swap_may_change_in_all_kinds_has_only_allowed_reads() {
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let mut n: usize = 0;
        for g in &gates {
            for f in g.foes.iter().filter(|f| f.node.starts_with(TYPED)) {
                assert!(!f.safe || f.reads.iter().all(|x| x == DEAD || x == ALIVE || x == DELAY), "{} {:x}: a safe node reads something else", g.id, f.hash);
                if gate_plan::changeable_in(g, f, true) && gate_plan::room_in(g, &[], true).is_ok() {
                    assert!(f.safe && f.reads.iter().all(|x| x == DEAD || x == ALIVE || x == DELAY), "{} {:x} {:?}", g.id, f.hash, f.reads);
                    n += 1;
                }
                assert!(!f.safe || gate_plan::fit_in(g, f, true));
                assert!(!gate_plan::fit_in(g, f, false), "{} {:x}: Logic and Any kind never admit a typed node", g.id, f.hash);
            }
        }
        println!("{n} typed enemies of open All rooms checked");
        assert!(n >= 30, "{n}");
    }
}
