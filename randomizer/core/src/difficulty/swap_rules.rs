use std::collections::BTreeMap;
use std::collections::HashSet as Set;

use crate::byml::Node;
use crate::difficulty::ambush::{vec3, yaw_of};
use crate::difficulty::extras::{gyaml, pos, room};
use crate::difficulty::horde::{Class, Kind};
use crate::difficulty::leevers;
use crate::difficulty::swap::{Guard, COUNTED_REACH};
use crate::difficulty::swap_any;
use crate::error::{Error as Er, Res};
use crate::romfs::Romfs;

pub const GATE: Kind = Kind { gyaml: leevers::SMALL_CLASS, class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false };

pub const SHY: &str = "Enemy_Tektite";
pub const INDOOR_BOXES: &[&str] = &["IndoorAreaBox"];
pub const INDOOR_PLACES: &[&str] = &["TimeTemple"];
pub const AREA: &str = "LocationArea";
pub const PLACE_KEY: &str = "Location";
pub const MARGIN_FLAT: f32 = 2.0;
pub const MARGIN_RISE: f32 = 3.0;
pub const MIDDLE: &str = "Enemy_MiddleBoss_Lizalfos";
pub const PARTNER: &str = "Reference";
pub const SCAFFOLD: &str = "Scaffold";
pub const SCAFFOLDS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub c: [f32; 3],
    pub half: [f32; 3],
    pub yaw: f32,
}

impl Zone {
    pub fn holds(&self, p: [f32; 3]) -> bool {
        let d: [f32; 3] = [p[0] - self.c[0], p[1] - self.c[1], p[2] - self.c[2]];
        if d[1].abs() > self.half[1] + MARGIN_RISE {
            return false;
        }
        [self.yaw, -self.yaw].iter().any(|t| {
            let (s, c): (f32, f32) = t.sin_cos();
            (d[0] * c - d[2] * s).abs() <= self.half[0] + MARGIN_FLAT && (d[0] * s + d[2] * c).abs() <= self.half[2] + MARGIN_FLAT
        })
    }
}

pub fn zone_of(a: &Node) -> Option<Zone> {
    let n: &str = gyaml(a);
    let named: bool = n == AREA && a.get("Dynamic").and_then(|d| d.get(PLACE_KEY)).and_then(|v| v.as_str()).is_some_and(|l| INDOOR_PLACES.contains(&l));
    if !INDOOR_BOXES.contains(&n) && !named {
        return None;
    }
    let s: [f32; 3] = vec3(a, "Scale")?;
    let r: [f32; 3] = vec3(a, "Rotate").unwrap_or([0.0; 3]);
    Some(Zone { c: pos(a)?, half: [s[0] / 2.0, s[1] / 2.0, s[2] / 2.0], yaw: yaw_of(r).unwrap_or(r[1]) })
}

pub fn zones(acts: &[Node]) -> Vec<Zone> {
    acts.iter().filter_map(zone_of).collect()
}

#[derive(Clone, Debug, Default)]
pub struct Spots {
    pub locked: Set<i32>,
    pub locks: Vec<[f32; 3]>,
    pub zones: Vec<Zone>,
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

pub fn indoors(g: &Guard, a: &Node) -> bool {
    pos(a).is_some_and(|p| g.spots.zones.iter().any(|z| z.holds(p)))
}

pub fn allowed(g: &Guard, a: &Node, to: &str) -> bool {
    (to != GATE.gyaml || !tight(g, a)) && (!to.starts_with(SHY) || !indoors(g, a))
}

pub fn add_gate(all: &mut BTreeMap<&'static str, Vec<(String, Node)>>) {
    if let Some(s) = all.get(leevers::BASE).cloned() {
        all.insert(GATE.gyaml, s);
    }
}

fn linked(a: &Node, name: &str) -> usize {
    a.get("Links").and_then(|l| l.as_arr()).map_or(0, |l| l.iter().filter(|x| x.get("Name").and_then(|v| v.as_str()) == Some(name)).count())
}

pub fn middle_boss_ready(a: &Node) -> bool {
    gyaml(a) != MIDDLE || (linked(a, PARTNER) >= 1 && linked(a, SCAFFOLD) >= SCAFFOLDS)
}

pub fn check_middle_boss(acts: &[Node], file: &str) -> Res<()> {
    if acts.iter().any(|a| !middle_boss_ready(a)) {
        return Err(Er::Msg(format!("{file}: a {MIDDLE} has no {PARTNER} link and {SCAFFOLDS} {SCAFFOLD} links, the game reads past the end of its links and crashes")));
    }
    Ok(())
}

pub fn mentions(raw: &[u8]) -> bool {
    let n: &[u8] = MIDDLE.as_bytes();
    raw.windows(n.len()).any(|w| w == n)
}

pub fn check_outs(rf: &mut Romfs, outs: &[crate::staging::Out]) -> Res<()> {
    for o in outs.iter().filter(|o| o.path.starts_with("Banc/") && o.path.ends_with(crate::difficulty::extras::EXT)) {
        let raw: Vec<u8> = rf.zs.decompress(&o.z)?;
        if !mentions(&raw) {
            continue;
        }
        let y: crate::byml::Byml = crate::byml::Byml::parse(&raw)?;
        check_middle_boss(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]), &o.path)?;
    }
    Ok(())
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
        swap::swap_list(map, &mut out, &vanilla, &pool, &g, &seen, &mut mixed, 100, &mut crate::rng::Rng::from_text(seed), &mut crate::difficulty::swap_mix::Deal::plain())
    }

    fn pooled_any(map: &str, list: &[Node], seed: &str) -> Vec<(u64, String, String)> {
        let sand: Node = put("Enemy_Leever_Fixed", 0x8_0000_0001, [900.0, 50.0, 900.0], vec![("Far", Node::Bool(true))]);
        let both: Vec<Node> = list.iter().cloned().chain(std::iter::once(sand)).collect();
        let mut seen: Map<u64, u32> = Map::new();
        for a in &both {
            crate::difficulty::extras::tally(a, &mut seen);
        }
        let mut all: BTreeMap<&'static str, Vec<(String, Node)>> = swap::donors(&both, &seen);
        add_gate(&mut all);
        let pool: swap::Pool = swap::Pool { here: swap::donors(list, &seen), all };
        let g: Guard = guard(map, list, &seen);
        let s: swap_any::Site = swap_any::site(list, None);
        let vanilla: Set<u64> = list.iter().filter_map(crate::placement::hash_of).collect();
        let mut out: Vec<Node> = list.to_vec();
        let mut mixed: Map<i64, Map<String, u32>> = swap::mix(list, g.dungeon);
        swap_any::swap_list(map, &mut out, &vanilla, &pool, &g, &s, &seen, None, &mut mixed, &mut Vec::new(), 100, seed, false, &mut crate::difficulty::swap_mix::Deal::plain(), None)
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

    fn vecn(v: [f32; 3]) -> Node {
        Node::Arr(v.iter().map(|x| Node::F32(*x)).collect())
    }

    fn with(mut a: Node, k: &str, v: Node) -> Node {
        a.set(k, v);
        a
    }

    #[test]
    fn the_temple_of_time_counts_as_indoors_and_the_front_yard_does_not() {
        let temple: Node = with(put(AREA, 0x1, [108.45, 103.5, -26.87], vec![(PLACE_KEY, Node::Str("TimeTemple".to_string()))]), "Scale", vecn([48.0, 3.0, 18.0]));
        let g: Guard = guard("Market_Child", &[temple], &Map::new());
        let spawn: Node = put("Enemy_Tektite_Red", 0x2, [99.5, 105.2, -34.0], Vec::new());
        let yard: Node = put("Enemy_Tektite_Red", 0x3, [99.5, 105.2, -80.0], Vec::new());
        assert!(indoors(&g, &spawn) && !indoors(&g, &yard));
        assert!(!allowed(&g, &spawn, "Enemy_Tektite_Red") && !allowed(&g, &spawn, "Enemy_Tektite_Blue"));
        assert!(allowed(&g, &spawn, "Enemy_Wolfos") && allowed(&g, &yard, "Enemy_Tektite_Red"));
    }

    #[test]
    fn indoor_boxes_turn_with_their_yaw_and_dungeons_have_none() {
        let boxed: Node = with(with(put("IndoorAreaBox", 0x4, [0.0, 10.0, 0.0], Vec::new()), "Scale", vecn([20.0, 4.0, 2.0])), "Rotate", vecn([0.0, std::f32::consts::FRAC_PI_2, 0.0]));
        let g: Guard = guard("HyruleField_Adult", std::slice::from_ref(&boxed), &Map::new());
        let along: Node = put("Enemy_Tektite_Red", 0x5, [0.0, 10.0, 9.0], Vec::new());
        let across: Node = put("Enemy_Tektite_Red", 0x6, [9.0, 10.0, 0.0], Vec::new());
        let far: Node = put("Enemy_Tektite_Red", 0x7, [0.0, 10.0, 30.0], Vec::new());
        let high: Node = put("Enemy_Tektite_Red", 0x8, [0.0, 30.0, 0.0], Vec::new());
        assert!(indoors(&g, &along) && !indoors(&g, &across) && !indoors(&g, &far) && !indoors(&g, &high));
        let room: Node = put("Enemy_Keese", 0x9, [500.0, 0.0, 0.0], vec![(ROOM, Node::I32(1))]);
        let d: Guard = guard("ForestTemple", &[boxed, room], &Map::new());
        assert!(d.dungeon && d.spots.zones.is_empty() && !indoors(&d, &along) && allowed(&d, &along, "Enemy_Tektite_Red"));
    }

    #[test]
    fn a_ground_enemy_never_becomes_a_tektite_inside_an_indoor_box() {
        let boxed: Node = with(put("IndoorAreaBox", 0x4, [0.0, 0.0, 0.0], Vec::new()), "Scale", vecn([100.0, 10.0, 100.0]));
        let tek: Node = put("Enemy_Tektite_Red", 0x8_0000_0002, [900.0, 50.0, 900.0], vec![("Far", Node::Bool(true))]);
        let (mut inside, mut outside): (usize, usize) = (0, 0);
        for seed in ["a", "b", "c", "d", "e", "f"] {
            for (x, count) in [(0.0, &mut inside), (400.0, &mut outside)] {
                let list: Vec<Node> = (0..12).map(|i| put("Enemy_Wolfos", 0x9_0000_0000 + i, [x + i as f32 * 3.0, 0.0, 0.0], Vec::new())).chain([boxed.clone(), tek.clone()]).collect();
                *count += pooled_any("HyruleField_Adult", &list, seed).iter().filter(|s| s.2.starts_with(SHY)).count();
            }
        }
        eprintln!("Tektite replacements: {inside} inside an indoor box, {outside} outside it (72 slots each)");
        assert!(inside == 0 && outside > 0);
    }

    #[test]
    #[ignore = "needs can_be_placed true for Enemy_Tektite_Blue or Enemy_Tektite_Red in data/enemy_kinds.json"]
    fn the_game_maps_have_indoor_boxes_and_no_swap_puts_a_tektite_in_one() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let mut vans: BTreeMap<String, Vec<Node>> = BTreeMap::new();
        let mut seen: Map<u64, u32> = Map::new();
        for f in crate::difficulty::extras::files(&rf).unwrap() {
            let y: crate::byml::Byml = rf.read_byml(&f).unwrap();
            crate::difficulty::extras::tally(&y.root, &mut seen);
            if let Some(m) = crate::difficulty::horde::map_of(&f) {
                vans.entry(m).or_default().extend(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().cloned());
            }
        }
        let temple: [f32; 3] = [99.5, 105.2, -34.0];
        let g: Guard = guard("Market_Child", &vans["Market_Child"], &seen);
        assert!(g.spots.zones.iter().any(|z| z.holds(temple)), "the Temple of Time spawn point is not in a zone");
        let boxes: usize = vans.iter().filter(|(m, _)| m.starts_with("HyruleField")).map(|(_, v)| zones(v).len()).sum();
        let mut cover: usize = 0;
        for (m, v) in &vans {
            let z: Vec<Zone> = zones(v);
            cover += v.iter().filter(|a| crate::difficulty::horde::fighting(gyaml(a)) && pos(a).is_some_and(|p| z.iter().any(|x| x.holds(p)))).count();
            if !z.is_empty() {
                eprintln!("indoor boxes: {m} {}", z.len());
            }
        }
        eprintln!("indoor boxes in the Hyrule Field maps: {boxes}; vanilla fighting enemies inside a box: {cover}");
        assert!(boxes > 0);
        let mut placed: usize = 0;
        let mut boxed: Vec<String> = Vec::new();
        for mode in [swap::Mode::Ground, swap::Mode::Any, swap::Mode::All] {
            for i in 0..6 {
                let all: Vec<(crate::staging::Out, Vec<swap::Swap>)> = swap::made_as(&mut rf, &none, &format!("tek-{i}"), mode.share(), mode).unwrap();
                for (o, ss) in &all {
                    let now: crate::byml::Byml = crate::byml::Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                    let list: &[Node] = now.root.get("Actors").and_then(|l| l.as_arr()).unwrap();
                    for s in ss.iter().filter(|s| s.to.starts_with(SHY)) {
                        let z: Vec<Zone> = zones(&vans[&s.map]);
                        let a: &Node = list.iter().find(|a| crate::placement::hash_of(a) == Some(s.hash)).unwrap();
                        if z.iter().any(|x| x.holds(pos(a).unwrap())) {
                            boxed.push(format!("{mode:?} tek-{i} {} {:x} {}", s.map, s.hash, s.to));
                        }
                        placed += 1;
                    }
                }
            }
        }
        eprintln!("Tektites placed over 18 builds: {placed}, inside an indoor box: {}", boxed.len());
        assert!(boxed.is_empty(), "{boxed:?}");
        assert!(placed > 0);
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
    #[ignore = "needs can_be_placed true for Enemy_Leever_Gate in data/enemy_kinds.json"]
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

    fn link(name: &str) -> Node {
        Node::Map(vec![("Dst".to_string(), Node::U64(7)), ("Gyaml".to_string(), Node::Str(name.to_string())), ("Name".to_string(), Node::Str(name.to_string())), ("Src".to_string(), Node::U64(9))])
    }

    fn lizalfos(refs: usize, scaffolds: usize) -> Node {
        let mut l: Vec<Node> = (0..refs).map(|_| link(PARTNER)).collect();
        l.extend((0..scaffolds).map(|_| link(SCAFFOLD)));
        with(put(MIDDLE, 0x77, [0.0, 0.0, 0.0], Vec::new()), "Links", Node::Arr(l))
    }

    #[test]
    fn a_middle_boss_lizalfos_needs_its_partner_and_two_scaffolds() {
        assert!(check_middle_boss(&[lizalfos(1, 2)], "x").is_ok() && check_middle_boss(&[lizalfos(1, 7)], "x").is_ok());
        for (r, s) in [(0, 0), (0, 7), (1, 0), (1, 1)] {
            assert!(check_middle_boss(&[lizalfos(r, s)], "x").is_err(), "{r} {s}");
        }
        assert!(check_middle_boss(&[put("Enemy_Lizalfos", 1, [0.0; 3], Vec::new())], "x").is_ok());
        let bare: Node = put(MIDDLE, 0x78, [0.0; 3], Vec::new());
        assert!(check_middle_boss(&[bare], "Banc/x").unwrap_err().to_string().contains("Banc/x"));
    }

    #[test]
    fn a_map_without_the_middle_boss_name_is_skipped_by_the_byte_search() {
        assert!(!mentions(b"Enemy_Lizalfos Enemy_Wolfos") && !mentions(b"") && !mentions(b"Enemy_MiddleBoss_Liz"));
        assert!(mentions(b"\0Enemy_MiddleBoss_Lizalfos\0") && mentions(MIDDLE.as_bytes()));
    }

    #[test]
    fn no_pool_can_pick_a_middle_boss_lizalfos() {
        assert!(swap::class(MIDDLE).is_none() && swap_any::target(MIDDLE, true).is_none() && crate::difficulty::horde::kind(MIDDLE).is_none());
        assert!(crate::difficulty::horde::NEVER.iter().any(|n| MIDDLE.starts_with(n)));
        assert!(crate::difficulty::horde::KINDS.iter().all(|k| !k.gyaml.starts_with("Enemy_MiddleBoss")));
        assert!(crate::difficulty::spawn::ENEMIES.iter().all(|e| !e.starts_with("Enemy_MiddleBoss")));
        assert!(!GATE.gyaml.starts_with("Enemy_MiddleBoss"));
    }

    #[test]
    fn the_game_maps_keep_every_middle_boss_lizalfos_with_its_links_after_every_swap() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let mut bosses: usize = 0;
        for f in crate::difficulty::extras::files(&rf).unwrap() {
            let y: crate::byml::Byml = rf.read_byml(&f).unwrap();
            let acts: &[Node] = y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]);
            bosses += acts.iter().filter(|a| gyaml(a) == MIDDLE).count();
            assert!(check_middle_boss(acts, &f).is_ok(), "{f}");
        }
        eprintln!("vanilla middle boss Lizalfos: {bosses}");
        assert!(bosses > 0);
        assert!(check_middle_boss(&[lizalfos(0, 0)], "bare").is_err());
        for mode in [swap::Mode::Ground, swap::Mode::Any] {
            let all: Vec<(crate::staging::Out, Vec<swap::Swap>)> = swap::made_as(&mut rf, &none, "mb-0", swap::SHARE, mode).unwrap();
            let outs: Vec<crate::staging::Out> = all.into_iter().map(|(o, _)| o).collect();
            check_outs(&mut rf, &outs).unwrap();
        }
    }
}
