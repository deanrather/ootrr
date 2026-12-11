use crate::ainb::{audit, Ainb, Input, Plug};
use crate::difficulty::saved_flags;
use crate::error::{Error as E, Res};
use crate::gerudo_card::{give_queries, qpos, queries, BOOL, BOOL_IN};

pub const LOCK_SET: &str = "DungeonSwitchShutterWithLockSet_3b94.logic.module";
pub const INSTANCE: &str = "InstanceName";
pub const OR: &str = "OperateOR";
pub const FALSE_OUT: i16 = 0;
pub const OFF: [u8; 4] = [0; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lock {
    PlusZ,
    MinusZ,
}

impl Lock {
    pub fn input(&self) -> &'static str {
        match self {
            Lock::PlusZ => "LockPlusZ",
            Lock::MinusZ => "LockMinusZ",
        }
    }

    pub fn bar(&self) -> &'static str {
        match self {
            Lock::PlusZ => "SwitchShutterPlusZ",
            Lock::MinusZ => "SwitchShutterMinusZ",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub shutter: u64,
    pub module: &'static str,
    pub instance: &'static str,
    pub lock: Lock,
    pub yaw: f32,
}

pub fn graph_of(module: &str) -> Option<String> {
    let name: &str = module.rsplit('/').next()?.strip_suffix(".logic.module.ain")?;
    Some(format!("Logic/{name}.logic.module.ainb"))
}

pub fn shutter_of(a: &Ainb, instance: &str) -> Res<usize> {
    let hits: Vec<usize> = a.find_els(LOCK_SET).into_iter().filter(|&i| a.prop_str(i, INSTANCE) == Some(instance)).collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        _ => Err(E::Msg(format!("timed gems: the door module holds {} lock sets named {instance}, the game files differ", hits.len()))),
    }
}

pub fn link_bool(a: &mut Ainb, i: usize, name: &str, src: usize, out: i16) -> Res<()> {
    let g: usize = a.find_in(i, BOOL, name).ok_or_else(|| E::Msg(format!("timed gems: the door has no {name} input")))?;
    let x: Input = a.input(BOOL, g).ok_or(E::Format("timed gems: door input out of range"))?;
    if x.src != -1 || x.val != OFF {
        return Err(E::Msg(format!("timed gems: the door's {name} is already fed or set, the game files differ")));
    }
    let from: i16 = i16::try_from(src).map_err(|_| E::Format("timed gems: element index too large"))?;
    let o: usize = g * BOOL_IN;
    let rec: &mut [u8] = a.ins[BOOL].get_mut(o..o + BOOL_IN).ok_or(E::Format("timed gems: door input out of range"))?;
    rec[4..6].copy_from_slice(&from.to_le_bytes());
    rec[6..8].copy_from_slice(&out.to_le_bytes());
    rec[8..12].copy_from_slice(&0u32.to_le_bytes());
    let nm: u32 = a.pool.add(name);
    let n: usize = a.params[i].group(0).len();
    a.params[i].add_plug(0, n, Plug { a: src as u32, b: nm, extra: Vec::new() })?;
    let mut want: Vec<u16> = queries(a, i);
    let q: u16 = qpos(a, src)?;
    if !want.contains(&q) {
        want.push(q);
    }
    give_queries(a, i, &want)
}

pub fn lock(raw: &[u8], d: &Door, flag: &str, seed: &str) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let door: usize = shutter_of(&a, d.instance)?;
    let read: usize = saved_flags::logic_get(&mut a, flag, &format!("{seed} read"))?;
    let not: usize = crate::difficulty::gems::one_input(&mut a, OR, &format!("{seed} not"), read, 0)?;
    link_bool(&mut a, door, d.lock.input(), not, FALSE_OUT)?;
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("timed gems: the door module no longer checks out: {}", bad.join(", "))));
    }
    a.write()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byml::{Byml, Node};
    use crate::difficulty::ambush::text;
    use crate::difficulty::gems::{file, names, Reward, ROOMS, ROOM_KEY};
    use crate::placement::hash_of;
    use crate::romfs::Romfs;
    use std::path::PathBuf as PB;

    fn dump() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.is_dir() {
            Some(p)
        } else {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            None
        }
    }

    fn doors() -> Vec<(&'static crate::difficulty::gems::Room, Door)> {
        ROOMS.iter().filter_map(|r| match r.reward {
            Reward::Door(d) => Some((r, d)),
            Reward::Chest => None,
        }).collect()
    }

    #[test]
    fn a_module_path_maps_to_its_graph_file() {
        assert_eq!(graph_of("Logic/Module/A_Prefab/A_Prefab_7ec0.logic.module.ain"), Some("Logic/A_Prefab_7ec0.logic.module.ainb".to_string()));
        assert_eq!(graph_of("Logic/Module/A/A.ainb"), None);
        assert_eq!((Lock::PlusZ.input(), Lock::MinusZ.input()), ("LockPlusZ", "LockMinusZ"));
    }

    #[test]
    fn the_lock_reads_not_our_flag_like_the_games_own_silver_rupee_doors() {
        let Some(root) = dump() else {
            return;
        };
        let rf: Romfs = Romfs::open(&root).unwrap();
        let mine: Vec<(&crate::difficulty::gems::Room, Door)> = doors();
        assert!(!mine.is_empty(), "a shipped room uses door mode");
        for (r, d) in mine {
            let path: String = graph_of(d.module).unwrap();
            let raw: Vec<u8> = rf.read(&path).unwrap();
            let was: Ainb = Ainb::parse(&raw).unwrap();
            assert_eq!(was.write().unwrap(), raw);
            let flag: String = names(r, None, 0).saved;
            let out: Vec<u8> = lock(&raw, &d, &flag, "t").unwrap();
            let b: Ainb = Ainb::parse(&out).unwrap();
            assert_eq!(b.write().unwrap(), out, "the edited module reads back");
            assert!(audit(&b).is_empty(), "{:?}", audit(&b));
            assert_eq!(b.els.len(), was.els.len() + 2, "one flag read and one OR, nothing else");
            let door: usize = shutter_of(&b, d.instance).unwrap();
            let x: Input = b.input(BOOL, b.find_in(door, BOOL, d.lock.input()).unwrap()).unwrap();
            assert!(x.src >= 0);
            let or: usize = x.src as usize;
            assert_eq!((b.el_name(or), x.plug), (OR, FALSE_OUT), "the lock holds while the OR of the flag is false");
            let y: Input = b.input(BOOL, b.find_in(or, BOOL, "BoolMulti").unwrap()).unwrap();
            assert_eq!(b.el_name(y.src as usize), saved_flags::LOGIC_GET);
            assert_eq!(b.in_str(y.src as usize, saved_flags::LOGIC_NAME), Some(flag.as_str()));
            assert!(b.params[door].group(0).iter().any(|p| p.a as usize == or && b.pool.get(p.b) == Some(d.lock.input())));
            assert!(queries(&b, door).contains(&qpos(&b, or).unwrap()));
            let other: &str = if d.lock == Lock::MinusZ { "LockPlusZ" } else { "LockMinusZ" };
            for name in [other, "InvalidLatticePlusZ", "InvalidLatticeMinusZ", "DisableAttention", "PrefabAllCreate", "PrefabAllDelete", "IsRemoveSlider"] {
                let g: usize = b.find_in(door, BOOL, name).unwrap();
                assert_eq!(b.input(BOOL, g), was.input(BOOL, was.find_in(door, BOOL, name).unwrap()), "{name} is left alone");
            }
            assert!(lock(&out, &d, &flag, "t").is_err(), "a second patch is refused");
        }
    }

    #[test]
    fn the_games_forest_trial_door_has_the_same_shape() {
        let Some(root) = dump() else {
            return;
        };
        let rf: Romfs = Romfs::open(&root).unwrap();
        let a: Ainb = Ainb::parse(&rf.read("Logic/InsideGanonCastle_Level_Room_03_Prefab_71a7.logic.module.ainb").unwrap()).unwrap();
        let door: usize = a.find_els(LOCK_SET)[0];
        let x: Input = a.input(BOOL, a.find_in(door, BOOL, "LockPlusZ").unwrap()).unwrap();
        assert_eq!((a.el_name(x.src as usize), x.plug, x.flags), (OR, FALSE_OUT, 0));
        let y: Input = a.input(BOOL, a.find_in(x.src as usize, BOOL, "BoolMulti").unwrap()).unwrap();
        assert_eq!(a.el_name(y.src as usize), "HoldGameDataGetBoolSimple");
        assert!(a.params[door].group(0).iter().any(|p| p.a as usize == x.src as usize));
    }

    fn refs_of(g: &Node) -> Vec<(String, u64)> {
        g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]).iter().filter_map(|x| Some((text(x, "Id").to_string(), match x.get("Reference")? {
            Node::U64(v) => *v,
            _ => return None,
        }))).collect()
    }

    fn room_of(n: &Node) -> Option<i32> {
        match n.get("Dynamic").and_then(|d| d.get(ROOM_KEY)) {
            Some(Node::I32(v)) => Some(*v),
            _ => None,
        }
    }

    #[test]
    fn the_lock_holds_the_switch_side_and_the_room_keeps_a_free_door() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for (r, d) in doors() {
            let y: Byml = rf.read_byml(&file(r, "Static")).unwrap();
            let acts: &[Node] = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
            let groups: &[Node] = y.root.get("AiGroups").and_then(|a| a.as_arr()).unwrap();
            let mine: Vec<&Node> = groups.iter().filter(|g| text(g, "Logic") == d.module).collect();
            assert_eq!(mine.len(), 1, "one group runs the door's room module");
            let refs: Vec<(String, u64)> = refs_of(mine[0]);
            assert!(refs.iter().any(|(_, h)| *h == d.shutter), "the module's group holds the shutter");
            let bars: Vec<&Node> = refs.iter().filter_map(|(_, h)| acts.iter().find(|a| hash_of(a) == Some(*h))).filter(|a| text(a, "Name") == d.lock.bar()).collect();
            assert_eq!(bars.len(), 1, "the lock's bar {}", d.lock.bar());
            assert_eq!(room_of(bars[0]), r.room, "the lock holds the player in the room with the switch, the side he comes from");
            let shutter: &Node = acts.iter().find(|a| hash_of(a) == Some(d.shutter)).unwrap();
            let others: Vec<&Node> = acts.iter().filter(|a| text(a, "Gyaml") == text(shutter, "Gyaml") && hash_of(a) != Some(d.shutter) && room_of(a) == r.room).collect();
            assert!(!others.is_empty(), "the room has another door");
            for o in others {
                let h: u64 = hash_of(o).unwrap();
                let g: &Node = groups.iter().find(|g| refs_of(g).iter().any(|(_, x)| *x == h)).unwrap();
                assert!(text(g, "Logic").contains("DungeonSwitchShutterSet_3e0e"), "the other door {h} is a plain shutter with both locks fixed open: {}", text(g, "Logic"));
            }
        }
    }

    fn users(part: usize) {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut files: Vec<String> = rf.list("Banc").unwrap().into_iter().filter(|p| p.ends_with(".bcett.byml.zs")).collect();
        files.sort();
        for (_, d) in doors() {
            let key: &[u8] = d.module.as_bytes();
            let graph: String = graph_of(d.module).unwrap();
            for (i, p) in files.iter().enumerate() {
                if i % USER_PARTS != part {
                    continue;
                }
                let raw: Vec<u8> = rf.read_zs(p).unwrap();
                if raw.windows(key.len()).any(|w| w == key) {
                    assert!(p.starts_with(&format!("Banc/{}/", crate::difficulty::gems::WELL)) && p.ends_with("_Static.bcett.byml.zs"), "{p} also runs {graph}: an edit would reach it");
                }
            }
        }
    }

    const USER_PARTS: usize = 4;

    parts!(users, the_door_module_is_used_by_its_own_map_only_0 = 0, the_door_module_is_used_by_its_own_map_only_1 = 1, the_door_module_is_used_by_its_own_map_only_2 = 2, the_door_module_is_used_by_its_own_map_only_3 = 3);
}
