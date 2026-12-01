use std::collections::BTreeMap;
use std::collections::HashSet as Set;

use crate::byml::Node;
use crate::difficulty::extras::{pos, room};
use crate::difficulty::horde::{Class, Kind};
use crate::difficulty::leevers;
use crate::difficulty::swap::{Guard, COUNTED_REACH};
use crate::difficulty::swap_any;

pub const GATE: Kind = Kind { gyaml: leevers::SMALL_CLASS, class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false };

#[derive(Clone, Debug, Default)]
pub struct Spots {
    pub locked: Set<i32>,
    pub locks: Vec<[f32; 3]>,
}

impl Spots {
    pub fn of(acts: &[Node]) -> Spots {
        let mut s: Spots = Spots::default();
        for a in acts.iter().filter(|a| swap_any::locking(a)) {
            match (room(a), pos(a)) {
                (Some(r), _) => {
                    s.locked.insert(r);
                }
                (None, Some(p)) => s.locks.push(p),
                _ => {}
            }
        }
        s
    }
}

fn flat(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

pub fn tight(g: &Guard, a: &Node) -> bool {
    let Some(p) = pos(a) else {
        return true;
    };
    let r: Option<i32> = room(a);
    let counted: bool = match r {
        Some(r) if g.dungeon => g.counted.contains(&r),
        _ => g.counters.iter().any(|c| flat(*c, p) < COUNTED_REACH),
    };
    counted || r.is_some_and(|r| g.spots.locked.contains(&r)) || g.spots.locks.iter().any(|l| flat(*l, p) < swap_any::LOCK_REACH)
}

pub fn allowed(g: &Guard, a: &Node, to: &str) -> bool {
    to != GATE.gyaml || !tight(g, a)
}

pub fn add_gate(all: &mut BTreeMap<&'static str, Vec<(String, Node)>>) {
    if let Some(s) = all.get(leevers::BASE).cloned() {
        all.insert(GATE.gyaml, s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::extras::ROOM;
    use crate::difficulty::swap::{self, guard};
    use std::collections::HashMap as Map;

    fn put(g: &str, h: u64, p: [f32; 3], dynamic: Vec<(&str, Node)>) -> Node {
        let mut m: Vec<(String, Node)> = Vec::new();
        if !dynamic.is_empty() {
            m.push(("Dynamic".to_string(), Node::Map(dynamic.into_iter().map(|(k, v)| (k.to_string(), v)).collect())));
        }
        m.push(("Gyaml".to_string(), Node::Str(g.to_string())));
        m.push(("Hash".to_string(), Node::U64(h)));
        m.push(("Phive".to_string(), Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(h))]))])));
        m.push(("SRTHash".to_string(), Node::U32(h as u32)));
        m.push(("Translate".to_string(), Node::Arr(p.iter().map(|v| Node::F32(*v)).collect())));
        Node::Map(m)
    }

    #[test]
    fn the_leever_that_needs_no_sand_is_kept_out_of_counted_and_locked_rooms() {
        let counter: Node = put("Obj_EnemyCounter", 0x10, [0.0, 0.0, 0.0], Vec::new());
        let g: Guard = guard("HyruleField_Adult", &[counter], &Map::new());
        let near: Node = put("Enemy_Wolfos", 0x11, [10.0, 0.0, 0.0], Vec::new());
        let far: Node = put("Enemy_Wolfos", 0x12, [200.0, 0.0, 0.0], Vec::new());
        assert!(!allowed(&g, &near, GATE.gyaml) && allowed(&g, &far, GATE.gyaml) && allowed(&g, &near, "Enemy_Floormaster"));
        let lock: Node = put("Obj_Shutter", 0x13, [0.0, 0.0, 0.0], vec![(swap_any::LOCK_KEY, Node::Bool(true)), (ROOM, Node::I32(4))]);
        let inside: Node = put("Enemy_Wolfos", 0x14, [300.0, 0.0, 0.0], vec![(ROOM, Node::I32(4))]);
        let outside: Node = put("Enemy_Wolfos", 0x15, [300.0, 0.0, 0.0], vec![(ROOM, Node::I32(9))]);
        let d: Vec<Node> = vec![lock, inside.clone(), outside.clone()];
        let mut seen: Map<u64, u32> = Map::new();
        for a in &d {
            crate::difficulty::extras::tally(a, &mut seen);
        }
        let gd: Guard = guard("ForestTemple", &d, &seen);
        assert!(gd.dungeon && gd.spots.locked.contains(&4));
        assert!(!allowed(&gd, &inside, GATE.gyaml) && allowed(&gd, &outside, GATE.gyaml));
        let loose: Node = put("Obj_Shutter", 0x16, [0.0, 0.0, 0.0], vec![(swap_any::LOCK_KEY, Node::Bool(true))]);
        let gf: Guard = guard("HyruleField_Adult", &[loose], &Map::new());
        let close: Node = put("Enemy_Wolfos", 0x17, [10.0, 0.0, 0.0], Vec::new());
        assert!(!allowed(&gf, &close, GATE.gyaml));
    }

    fn pooled(map: &str, list: &[Node], seed: &str) -> Vec<(u64, String, String)> {
        let sand: Node = put("Enemy_Leever_Fixed", 0x8_0000_0001, [900.0, 50.0, 900.0], vec![("Far", Node::Bool(true)), (ROOM, Node::I32(99))]);
        let both: Vec<Node> = list.iter().cloned().chain(std::iter::once(sand)).collect();
        let mut seen: Map<u64, u32> = Map::new();
        for a in &both {
            crate::difficulty::extras::tally(a, &mut seen);
        }
        let mut all: BTreeMap<&'static str, Vec<(String, Node)>> = swap::donors(&both, &seen);
        add_gate(&mut all);
        let pool: swap::Pool = swap::Pool { here: swap::donors(list, &seen), all };
        let g: Guard = guard(map, list, &seen);
        let vanilla: Set<u64> = list.iter().filter_map(crate::placement::hash_of).collect();
        let mut out: Vec<Node> = list.to_vec();
        let mut mixed: Map<i64, Map<String, u32>> = swap::mix(list, g.dungeon);
        swap::swap_list(map, &mut out, &vanilla, &pool, &g, &seen, &mut mixed, 100, &mut crate::rng::Rng::from_text(seed))
    }

    #[test]
    fn a_ground_enemy_can_become_the_gate_leever_unless_its_room_is_counted() {
        let room: Vec<Node> = (0..12).map(|i| put("Enemy_Wolfos", 0x9_0000_0000 + i, [i as f32 * 3.0, 0.0, 0.0], vec![(ROOM, Node::I32(3))])).collect();
        let mut counted: Vec<Node> = room.clone();
        counted.push(put("Obj_EnemyCounter", 0x9_0000_0100, [0.0, 0.0, 0.0], vec![(ROOM, Node::I32(3))]));
        let (mut free, mut held): (usize, usize) = (0, 0);
        for seed in ["a", "b", "c", "d", "e", "f"] {
            free += pooled("ForestTemple", &room, seed).iter().filter(|s| s.2 == GATE.gyaml).count();
            held += pooled("ForestTemple", &counted, seed).iter().filter(|s| s.2 == GATE.gyaml).count();
        }
        eprintln!("gate Leevers in 72 free spots {free}, in 72 counted spots {held}");
        assert!(free > 0 && held == 0);
    }

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn the_gate_leever_is_staged_if_and_only_if_it_is_placed() {
        assert_eq!(leevers::classes(false, false), Vec::<&str>::new());
        assert_eq!(leevers::classes(false, true), vec![GATE.gyaml]);
        assert_eq!(leevers::classes(true, false), vec![leevers::SMALL_CLASS, leevers::GIANT_CLASS]);
        assert_eq!(leevers::classes(true, true), leevers::classes(true, false));
        let to = |t: &str| -> Vec<(crate::staging::Out, Vec<swap::Swap>)> {
            let s: swap::Swap = swap::Swap { map: "m".to_string(), file: "f".to_string(), hash: 1, from: "Enemy_Wolfos".to_string(), to: t.to_string() };
            vec![(crate::staging::Out { path: "f".to_string(), old: 0, new: 0, z: Vec::new() }, vec![s])]
        };
        assert!(swap::gates_placed(&to(GATE.gyaml)) && !swap::gates_placed(&to("Enemy_Floormaster")) && !swap::gates_placed(&[]));
    }

    #[test]
    fn the_game_maps_never_give_the_gate_leever_to_a_counted_or_locked_spot() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let mut vans: BTreeMap<String, Vec<Node>> = BTreeMap::new();
        for f in crate::difficulty::extras::files(&rf).unwrap() {
            if let Some(m) = crate::difficulty::horde::map_of(&f) {
                vans.entry(m).or_default().extend(rf.read_byml(&f).unwrap().root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().cloned());
            }
        }
        let mut seen: Map<u64, u32> = Map::new();
        for f in crate::difficulty::extras::files(&rf).unwrap() {
            crate::difficulty::extras::tally(&rf.read_byml(&f).unwrap().root, &mut seen);
        }
        let (mut placed, mut counted_maps): (usize, usize) = (0, 0);
        for mode in [swap::Mode::Ground, swap::Mode::Any] {
            for i in 0..6 {
                let all: Vec<(crate::staging::Out, Vec<swap::Swap>)> = swap::made_as(&mut rf, &none, &format!("gate-{i}"), swap::SHARE, mode).unwrap();
                for (o, ss) in &all {
                    let now: crate::byml::Byml = crate::byml::Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                    let list: &[Node] = now.root.get("Actors").and_then(|l| l.as_arr()).unwrap();
                    for s in ss.iter().filter(|s| s.to == GATE.gyaml) {
                        let van: &[Node] = &vans[&s.map];
                        let g: Guard = guard(&s.map, van, &seen);
                        let a: &Node = list.iter().find(|a| crate::placement::hash_of(a) == Some(s.hash)).unwrap();
                        assert!(!tight(&g, a), "{mode:?} {}: a gate Leever stands in a counted or locked spot", s.file);
                        assert!(s.from != leevers::BASE && swap::class(&s.from).is_some());
                        placed += 1;
                    }
                }
            }
        }
        for v in vans.values() {
            counted_maps += usize::from(v.iter().any(|a| crate::difficulty::extras::gyaml(a).starts_with(swap::COUNTER)));
        }
        eprintln!("gate Leevers placed over 12 builds: {placed}; maps with an enemy counter: {counted_maps}");
        assert!(placed > 0);
    }

    #[test]
    fn the_gate_leever_joins_the_pool_only_with_a_fixed_leever_to_copy() {
        let mut all: BTreeMap<&'static str, Vec<(String, Node)>> = BTreeMap::new();
        add_gate(&mut all);
        assert!(all.is_empty());
        all.insert(leevers::BASE, vec![("IsX".to_string(), Node::Bool(true))]);
        add_gate(&mut all);
        assert_eq!(all[GATE.gyaml], all[leevers::BASE]);
        assert!(swap::class(GATE.gyaml).is_some_and(|k| k.class == Class::Flat) && swap::class(leevers::BASE).is_some_and(|k| k.class == Class::Sand));
    }
}
