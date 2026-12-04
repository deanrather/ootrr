use crate::byml::{Byml, Node};
use crate::difficulty::extras::{gyaml, raw};
use crate::difficulty::gate_plan::{self, Change};
use crate::difficulty::{gate_kills, gate_rewire};
use crate::difficulty::gate_scan::{self, Maps, Place};
use crate::difficulty::ground::{self, Ground};
use crate::difficulty::horde::{self, Kind};
use crate::difficulty::{swap, swap_plando, swap_refs, wake};
use crate::difficulty::swap_plando::Entry;
use crate::difficulty::swap_plando_stage as sps;
use crate::difficulty::swap_any::Fit;
use crate::difficulty::swap_fit::{self, Table};
use crate::difficulty::swap_mix::Mix;
use crate::difficulty::swap_why::Why as W;
use crate::error::{Error, Res};
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const NOTE: &str = "Enemy randomizer (any kind, with logic): as Any kind, and the enemies of rooms that open when their enemies are beaten can change kind too, one for one, in the rooms the gate data lets change, to kinds that should die once and stay dead, where they have floor to stand on. Rooms without a reviewed logic row only get kinds that whatever beats the old enemy also beats. Stalfos, Dinolfos and the silver Iron Knuckle can be placed, at most one Iron Knuckle a map, and no Stalfos in a Spirit Temple room. Beamos (explosives only) never go into such a room; elsewhere they can replace ordinary enemies. The item logic of that seed asks for what kills the new kinds on every check and way a reviewed room guards. Experimental, not yet played in the game.";

pub fn wide(g: &str) -> bool {
    !gate_kills::pool_in(true).contains(&g)
}

fn stale(c: &Change, why: &str) -> Error {
    Error::Msg(format!("enemy randomizer: the game files do not match the gate catalog at {} {:x} ({why}); the seed was made for other game files", c.map, c.hash))
}

pub fn rekind(a: &Node, from: &Kind, to: &Kind, shape: &[(String, Node)], dungeon: bool, fit: Fit) -> Node {
    let mut n: Node = swap::swapped(a, from, to, shape, dungeon);
    swap_refs::carry(a, &mut n);
    swap::place(a, &mut n, fit.y, false);
    n
}

pub fn made(rf: &mut Romfs, have: Have, changes: &[Change]) -> Res<Vec<Out>> {
    made_in(rf, have, changes, false)
}

pub fn made_in(rf: &mut Romfs, have: Have, changes: &[Change], all: bool) -> Res<Vec<Out>> {
    made_forced(rf, have, changes, all, &[], &mut Vec::new())
}

#[allow(clippy::too_many_arguments)]
fn forced_node(rf: &Romfs, p: &Place, van: &[Node], every: &[Node], seen: &std::collections::HashMap<u64, u32>, a: &Node, c: &Change, e: &Entry, all: bool, notes: &mut Vec<String>) -> Res<Node> {
    let from: Kind = gate_scan::source_in(&c.from, true).unwrap_or(sps::NEUTRAL);
    let Some(to) = gate_scan::target(&c.to).or_else(|| swap_fit::target(&c.to).ok().copied()) else {
        let (n, ln): (Node, bool) = sps::generic_checked(rf, a, &c.to, every, seen, p.guard.dungeon, &format!("{} {:016x}", c.map, c.hash))?;
        forced_notes(notes, &sps::moved_why(p.map, van, &p.site, &p.guard, a, e, None), c, e, ln);
        return Ok(n);
    };
    let fit: Fit = if e.at.is_some() {
        forced_notes(notes, &sps::moved_why(p.map, van, &p.site, &p.guard, a, e, Some(&to)), c, e, false);
        Fit { y: None, big: false }
    } else {
        match p.fit_as(a, &to, all) {
            Some(f) => f,
            None => {
                notes.push(format!("{}: {}", sps::line(&c.map, e, &c.from), sps::FIT));
                Fit { y: None, big: false }
            }
        }
    };
    let shape: Vec<(String, Node)> = match p.pool.shape(to.gyaml) {
        Some(s) => s.clone(),
        None => {
            let (s, d): (Vec<(String, Node)>, Option<&Node>) = sps::donor_for(every, seen, to.gyaml).ok_or_else(|| sps::no_shape(to.gyaml, &format!("{} {:016x}", c.map, c.hash)))?;
            forced_notes(notes, &[], c, e, d.is_some_and(sps::linked));
            s
        }
    };
    let mut n: Node = rekind(a, &from, &to, &shape, p.guard.dungeon, fit);
    if to.gyaml == horde::wake_kind() {
        woken(&mut n);
    }
    Ok(n)
}

fn forced_notes(notes: &mut Vec<String>, ws: &[W], c: &Change, e: &Entry, ln: bool) {
    let mut seen: Vec<W> = Vec::new();
    for w in ws {
        if !seen.contains(w) {
            notes.push(sps::past(&c.map, e, &c.from, *w));
            seen.push(*w);
        }
    }
    if ln {
        notes.push(format!("{}: {}", sps::line(&c.map, e, &c.from), sps::LINKED));
    }
}

pub fn made_forced(rf: &mut Romfs, have: Have, changes: &[Change], all: bool, plando: &[Entry], notes: &mut Vec<String>) -> Res<Vec<Out>> {
    let mut out: Vec<Out> = Vec::new();
    if changes.is_empty() {
        return Ok(out);
    }
    let m: Maps = gate_scan::maps(rf)?;
    let every: Vec<Node> = if plando.is_empty() && !changes.iter().any(|c| wide(&c.to)) { Vec::new() } else { m.acts.values().flatten().cloned().collect() };
    let t: Option<Table> = if all { Some(swap_fit::table()?) } else { None };
    let mut names: Vec<&str> = changes.iter().map(|c| c.map.as_str()).collect();
    names.sort();
    names.dedup();
    for map in names {
        let floor: Option<Ground> = ground::load(rf, map)?;
        let mut p: Place = gate_scan::place(&m, map, floor.as_ref());
        p.table = t.as_ref();
        let mut left: Vec<&Change> = changes.iter().filter(|c| c.map == map).collect();
        for f in m.files.get(map).map(|v| v.as_slice()).unwrap_or(&[]) {
            let (b, id): (Vec<u8>, Option<u32>) = raw(rf, have, f)?;
            let mut y: Byml = Byml::parse(&b)?;
            let Some(list) = y.root.get_mut("Actors").and_then(|l| l.as_arr_mut()) else {
                continue;
            };
            let mut hit: bool = false;
            for a in list.iter_mut() {
                let Some(c) = hash_of(a).and_then(|h| left.iter().find(|c| c.hash == h).copied()) else {
                    continue;
                };
                if let Some(e) = plando.iter().find(|e| e.map() == c.map && e.hash == c.hash) {
                    let v: &Node = m.acts.get(map).and_then(|l| l.iter().find(|x| hash_of(x) == Some(c.hash))).unwrap_or(&*a);
                    if gyaml(v) != c.from {
                        return Err(stale(c, "another kind stands there"));
                    }
                    let van: &[Node] = m.acts.get(map).map(|l| l.as_slice()).unwrap_or(&[]);
                    let mut n: Node = forced_node(rf, &p, van, &every, &m.seen, v, c, e, all, notes)?;
                    sps::moved(&mut n, e);
                    *a = n;
                    left.retain(|x| x.hash != c.hash);
                    hit = true;
                    continue;
                }
                if gyaml(a) != c.from {
                    return Err(stale(c, "another kind stands there"));
                }
                if wide(&c.to) {
                    let (n, ln): (Node, bool) = sps::generic_checked(rf, a, &c.to, &every, &m.seen, p.guard.dungeon, &format!("{} {:016x}", c.map, c.hash))?;
                    if ln && !crate::difficulty::enemy_data::data()?.links_not_needed(&c.to) {
                        return Err(stale(c, "the only copy of the new kind has links"));
                    }
                    *a = n;
                    left.retain(|x| x.hash != c.hash);
                    hit = true;
                    continue;
                }
                let from: Kind = gate_scan::source_in(&c.from, all).ok_or_else(|| stale(c, "the old kind is not known"))?;
                let to: Kind = gate_scan::target(&c.to).ok_or_else(|| stale(c, "the new kind is not in the pool"))?;
                let fit: Fit = p.fit_as(a, &to, all).ok_or_else(|| stale(c, "the new kind no longer fits"))?;
                let shape: &Vec<(String, Node)> = p.pool.shape(to.gyaml).ok_or_else(|| stale(c, "the new kind has no parameters"))?;
                *a = rekind(a, &from, &to, shape, p.guard.dungeon, fit);
                if to.gyaml == horde::wake_kind() {
                    woken(a);
                }
                left.retain(|x| x.hash != c.hash);
                hit = true;
            }
            if hit {
                let new: Vec<u8> = y.write()?;
                out.push(Out { path: f.clone(), old: b.len(), new: new.len(), z: zs::compress_raw(&new, Some(id.unwrap_or(BANC_DICT)))? });
            }
        }
        if let Some(c) = left.first() {
            return Err(stale(c, "the placement is missing"));
        }
    }
    if changes.iter().any(|c| c.to == horde::wake_kind()) && !wake::done(rf, have)? {
        out.push(wake::stage(rf, have)?);
    }
    out.extend(gate_rewire::made(rf, have, &m, changes)?);
    Ok(out)
}

pub fn woken(a: &mut Node) {
    let mut d: Vec<(String, Node)> = match a.get("Dynamic") {
        Some(Node::Map(d)) => d.iter().filter(|e| e.0 != wake::KEY).cloned().collect(),
        _ => Vec::new(),
    };
    d.push((wake::KEY.to_string(), Node::Bool(true)));
    d.sort_by(|x, y| x.0.cmp(&y.0));
    a.set("Dynamic", Node::Map(d));
}

pub fn stage(rf: &mut Romfs, have: Have, seed: &str, mode: swap::Mode, notes: &mut Vec<String>) -> Res<Vec<Out>> {
    stage_with(rf, have, seed, mode, Mix::Random, false, &[], &[], notes)
}

#[allow(clippy::too_many_arguments)]
pub fn stage_with(rf: &mut Romfs, have: Have, seed: &str, mode: swap::Mode, draw: Mix, every: bool, forced: &[Change], plando: &[Entry], notes: &mut Vec<String>) -> Res<Vec<Out>> {
    let base: Vec<Change> = if mode.gated() { gate_plan::plan_every(seed, mode, draw, every)? } else { Vec::new() };
    if mode.gated() {
        notes.push(gate_plan::summary_at(&base, mode == swap::Mode::All, every));
    }
    notes.extend(forced.iter().map(|c| format!("Enemy plando: {} {:016x}: {} -> {} (an enemy the door of {} waits on)", c.map, c.hash, c.from, c.to, c.gate)));
    made_forced(rf, have, &swap_plando::merged(base, forced), mode == swap::Mode::All || !mode.gated(), plando, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::extras::{pos, room, ROOM};
    use crate::difficulty::gate_data::{self, Gate};
    use crate::difficulty::horde;

    #[test]
    fn a_gate_enemy_keeps_its_links_room_and_tied_keys() {
        let mut d: Vec<(String, Node)> = vec![("DeathGameDataFlag".to_string(), Node::Str("x".to_string())), (ROOM.to_string(), Node::I32(22)), ("Old".to_string(), Node::Bool(true))];
        d.sort_by(|x, y| x.0.cmp(&y.0));
        let a: Node = Node::Map(vec![("Dynamic".to_string(), Node::Map(d)), ("Gyaml".to_string(), Node::Str("Enemy_Floormaster".to_string())), ("Hash".to_string(), Node::U64(7)), ("Links".to_string(), Node::Arr(Vec::new())), ("Name".to_string(), Node::Str("n".to_string())), ("Translate".to_string(), Node::Arr(vec![Node::F32(1.0), Node::F32(2.0), Node::F32(3.0)]))]);
        let from: Kind = gate_scan::source("Enemy_Floormaster").unwrap();
        let to: &Kind = horde::kind("Enemy_Bubble_Green").unwrap();
        let n: Node = rekind(&a, &from, to, &[("New".to_string(), Node::I32(1))], true, Fit { y: Some(3.5), big: false });
        assert_eq!(gyaml(&n), "Enemy_Bubble_Green");
        assert_eq!(hash_of(&n), Some(7));
        assert!(n.get("Links").is_some() && n.get("Name").is_some());
        assert_eq!(room(&n), Some(22));
        let Some(Node::Map(dy)) = n.get("Dynamic") else {
            panic!("no Dynamic");
        };
        let keys: Vec<&str> = dy.iter().map(|e| e.0.as_str()).collect();
        assert_eq!(keys, vec!["DeathGameDataFlag", ROOM, "New"]);
        assert_eq!(pos(&n), Some([1.0, 3.5, 3.0]));
    }

    #[test]
    fn a_wall_keese_in_a_kill_room_keeps_its_spot_and_takes_the_fit_height() {
        let r: Vec<Node> = [-std::f32::consts::FRAC_PI_2, 0.0, std::f32::consts::PI].iter().map(|v| Node::F32(*v)).collect();
        let a: Node = Node::Map(vec![("Gyaml".to_string(), Node::Str("Enemy_Keese".to_string())), ("Hash".to_string(), Node::U64(9)), ("Rotate".to_string(), Node::Arr(r)), ("Translate".to_string(), Node::Arr(vec![Node::F32(10.0), Node::F32(5.0), Node::F32(30.0)]))]);
        let from: Kind = gate_scan::source("Enemy_Keese").unwrap();
        let to: &Kind = horde::kind("Enemy_Bubble_Green").unwrap();
        let n: Node = rekind(&a, &from, to, &[], true, Fit { y: Some(3.5), big: false });
        assert_eq!(pos(&n), Some([10.0, 3.5, 30.0]));
        let m: Node = rekind(&a, &from, to, &[], true, Fit { y: None, big: false });
        assert_eq!(pos(&m), Some([10.0, 5.0, 30.0]));
    }

    #[test]
    fn only_the_planned_gate_enemies_change_in_the_game_files_and_a_stale_plan_is_refused() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut total: usize = 0;
        let mut knights: usize = 0;
        let mut rewires: usize = 0;
        let mut floors: std::collections::BTreeMap<String, Option<Ground>> = std::collections::BTreeMap::new();
        for i in 0..12 {
            let changes: Vec<Change> = gate_plan::plan(&format!("files{i}")).unwrap();
            let outs: Vec<Out> = made(&mut rf, &none, &changes).unwrap();
            let mut found: usize = 0;
            let knight: bool = changes.iter().any(|c| c.to == horde::wake_kind());
            assert_eq!(outs.iter().filter(|o| o.path == wake::PACK).count(), knight as usize);
            knights += knight as usize;
            let modules: Vec<&Out> = outs.iter().filter(|o| o.path.ends_with(".ainb")).collect();
            let rewired: Vec<&str> = gate_rewire::REWIRES.iter().filter(|r| changes.iter().any(|c| c.gate == r.gate)).map(|r| r.module).collect();
            assert_eq!(modules.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), rewired);
            rewires += modules.len();
            for o in outs.iter().filter(|o| o.path != wake::PACK && !o.path.ends_with(".ainb")) {
                let old: Byml = rf.read_byml(&o.path).unwrap();
                let new: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                let (b, a): (&[Node], &[Node]) = (old.root.get("Actors").unwrap().as_arr().unwrap(), new.root.get("Actors").unwrap().as_arr().unwrap());
                assert_eq!(b.len(), a.len());
                for (x, y) in b.iter().zip(a.iter()) {
                    if x == y {
                        continue;
                    }
                    let c: &Change = changes.iter().find(|c| Some(c.hash) == hash_of(x)).unwrap();
                    assert_eq!((gyaml(x), crate::difficulty::tektites::plain(gyaml(y))), (c.from.as_str(), c.to.as_str()));
                    assert_eq!(y.get("Dynamic").and_then(|d| d.get(wake::KEY)).is_some(), c.to == horde::wake_kind(), "{c:?}");
                    assert_eq!((hash_of(x), room(x), x.get("Links"), x.get("Name"), x.get("Phive")), (hash_of(y), room(y), y.get("Links"), y.get("Name"), y.get("Phive")));
                    let (p, q): ([f32; 3], [f32; 3]) = (pos(x).unwrap(), pos(y).unwrap());
                    assert!(p[0] == q[0] && p[2] == q[2] && (p[1] - q[1]).abs() <= 7.0, "{c:?}");
                    if !floors.contains_key(&c.map) {
                        floors.insert(c.map.clone(), ground::load(&mut rf, &c.map).unwrap());
                    }
                    let lift: f32 = horde::lift_of(&gate_scan::target(&c.to).unwrap(), room(y).is_some());
                    let under: Option<(f32, u32)> = floors[&c.map].as_ref().and_then(|g| g.floor_near(q[0], q[1] - lift, q[2], 0.05, 0.05));
                    assert!(under.is_some(), "{c:?} has no floor under it at {q:?}");
                    assert!(rf.has(&format!("Pack/Actor/{}.pack.zs", c.to)).unwrap());
                    found += 1;
                    seen.insert(c.gate.clone());
                }
                let (Node::Map(top), Node::Map(now)) = (&old.root, &new.root) else {
                    panic!("no map");
                };
                assert_eq!(top.len(), now.len());
                for (k, v) in top.iter().filter(|e| e.0 != "Actors") {
                    assert_eq!(new.root.get(k), Some(v), "{k}");
                }
            }
            assert_eq!(found, changes.len());
            total += found;
        }
        println!("12 seeds: {total} gate enemies changed in the files ({knights} seeds with a silver Iron Knuckle and its wake edit), rooms {seen:?}, {rewires} room modules rewired");
        assert!(total > 12);
        let c: Change = gate_plan::plan("files0").unwrap().into_iter().next().unwrap();
        let wrong: Change = Change { from: "Enemy_Keese".to_string(), ..c.clone() };
        assert!(made(&mut rf, &none, &[wrong]).unwrap_err().to_string().contains("gate catalog"));
        let gone: Change = Change { hash: 1, ..c.clone() };
        assert!(made(&mut rf, &none, &[gone]).is_err());
        let g: &Gate = gates.iter().find(|g| g.id == c.gate).unwrap();
        assert!(g.foes.iter().any(|f| f.hash == c.hash));
    }

    fn fold(h: u64, b: &[u8]) -> u64 {
        b.iter().fold(h, |h, x| (h ^ *x as u64).wrapping_mul(0x0000_0100_0000_01B3))
    }

    #[test]
    fn the_older_scopes_plan_and_build_the_kill_room_changes_they_made_before_every_enemy_kill_rooms() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut got: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<gate_data::Rule> = gate_data::rules().unwrap();
        for m in [swap::Mode::Logic, swap::Mode::All] {
            let all: bool = m == swap::Mode::All;
            let mut h: u64 = 0xCBF2_9CE4_8422_2325;
            let mut n: usize = 0;
            for i in 0..50 {
                let p: Vec<Change> = gate_plan::plan_in(&gates, &rules, &format!("old-{i}"), gate_plan::share(m), all);
                n += p.len();
                h = fold(h, format!("{p:?}").as_bytes());
            }
            got.insert(format!("plain {m:?}"), format!("{n} {h:016x}"));
            for (name, mix) in crate::difficulty::swap_mix::MIXES {
                let mut h: u64 = 0xCBF2_9CE4_8422_2325;
                let mut n: usize = 0;
                for i in 0..50 {
                    let p: Vec<Change> = gate_plan::plan_with(&format!("old-{i}"), m, *mix).unwrap();
                    n += p.len();
                    h = fold(h, format!("{p:?}").as_bytes());
                }
                got.insert(format!("{name} {m:?}"), format!("{n} {h:016x}"));
            }
        }
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        for m in [swap::Mode::Logic, swap::Mode::All] {
            for i in 0..4 {
                let mut notes: Vec<String> = Vec::new();
                let outs: Vec<Out> = stage(&mut rf, &none, &format!("old-{i}"), m, &mut notes).unwrap();
                let mut h: u64 = 0xCBF2_9CE4_8422_2325;
                for o in &outs {
                    h = fold(fold(h, o.path.as_bytes()), &o.z);
                }
                h = fold(h, notes.join("\n").as_bytes());
                got.insert(format!("built {m:?} old-{i}"), format!("{} {h:016x}", outs.len()));
            }
        }
        for (k, v) in &got {
            println!("OLD SCOPE {k}: {v}");
        }
        crate::slice::pins::verify("kill_rooms_older_scopes", &got);
    }

    #[test]
    fn without_every_enemy_the_kill_room_plan_is_the_one_each_older_scope_and_mix_made() {
        let mut same: usize = 0;
        for m in [swap::Mode::Logic, swap::Mode::All] {
            for (name, mix) in crate::difficulty::swap_mix::MIXES {
                for i in 0..50 {
                    let s: String = format!("old-{i}");
                    let p: Vec<Change> = gate_plan::plan_with(&s, m, *mix).unwrap();
                    assert_eq!(p, gate_plan::plan_every(&s, m, *mix, false).unwrap(), "{m:?} {name} {s}");
                    if m != swap::Mode::All {
                        assert_eq!(p, gate_plan::plan_every(&s, m, *mix, true).unwrap(), "{m:?} {name} {s}");
                    }
                    assert!(p.iter().all(|c| !wide(&c.to)), "{m:?} {name} {s}");
                    same += 1;
                }
            }
        }
        println!("{same} plans checked");
    }

    #[test]
    fn in_every_enemy_each_planned_kill_room_kind_is_built_and_the_logic_asks_for_the_planned_kills() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let m: Maps = gate_scan::maps(&mut rf).unwrap();
        let every: Vec<Node> = m.acts.values().flatten().cloned().collect();
        let baked: std::collections::BTreeSet<String> = gate_data::catalog().unwrap().iter().flat_map(|g| g.foes.iter().flat_map(|f| f.wide.iter().cloned())).collect();
        for g in &baked {
            assert!(rf.has(&sps::pack(crate::difficulty::copies::origin(g))).unwrap(), "{g}: no pack");
            let donor: Option<(Vec<(String, Node)>, Option<&Node>)> = sps::donor_for(&every, &m.seen, g);
            assert!(donor.as_ref().is_some_and(|x| !sps::blocked(x.1, g)), "{g}: the catalog offers it but its only copy has links or none has parameters");
        }
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let mut p: crate::slice::support::Plan = crate::slice::support::plan(&crate::settings::Settings::default()).unwrap();
        p.difficulty.randomizer = swap::Mode::All;
        p.difficulty.every = true;
        let (mut n, mut wides, mut puts): (usize, usize, usize) = (0, 0, 0);
        for (name, mix) in crate::difficulty::swap_mix::MIXES.iter().filter(|m| ["random", "even", "nightmare"].contains(&m.0)) {
            p.difficulty.mix = *mix;
            for i in 0..20 {
                let seed: String = format!("every-built-{i}");
                let plan: Vec<Change> = gate_plan::plan_every(&seed, swap::Mode::All, *mix, true).unwrap();
                let mut notes: Vec<String> = Vec::new();
                let outs: Vec<Out> = stage_with(&mut rf, &none, &seed, swap::Mode::All, *mix, true, &[], &[], &mut notes).unwrap_or_else(|e| panic!("{name} {seed}: {e}"));
                let mut at: std::collections::HashMap<u64, String> = std::collections::HashMap::new();
                for o in outs.iter().filter(|o| o.path != wake::PACK && !o.path.ends_with(".ainb")) {
                    let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                    for a in y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]) {
                        if let Some(h) = hash_of(a) {
                            at.insert(h, crate::difficulty::tektites::plain(gyaml(a)).to_string());
                        }
                    }
                }
                for c in &plan {
                    assert_eq!(at.get(&c.hash), Some(&c.to), "{name} {seed}: {c:?}");
                    wides += usize::from(wide(&c.to));
                }
                n += plan.len();
                let (_, made): (crate::world::World, Vec<Change>) = crate::slice::generate::world_for(&d, &p, None, &seed, &[]).unwrap();
                assert_eq!(made, plan, "{name} {seed}");
                let terms: Vec<gate_plan::Term> = gate_plan::terms_at(&plan, true, true).unwrap();
                let mut s: crate::world::Spec = crate::slice::logic::spec(&d, &p.logic()).unwrap();
                let done: usize = crate::slice::enemy_rules::apply(&mut s.regions, &terms).unwrap();
                assert_eq!(done, terms.iter().map(|t| t.locations.len() + t.exits.len()).sum::<usize>(), "{name} {seed}");
                puts += done;
            }
        }
        println!("60 every-enemy builds: {n} kill-room changes all found in the written maps ({wides} to a wide kind), {puts} logic rules carry the planned kills");
        assert!(n > 0 && wides > 0);
    }
}
