use std::collections::BTreeMap;

use crate::ainb::build::LINKED;
use crate::ainb::{Ainb, Input, Reader};
use crate::byml::{Byml, Node};
use crate::difficulty::enemy_data::{self, Data, Kind};
use crate::difficulty::extras::{gyaml, raw};
use crate::difficulty::gate_reads::{ALIVE, DEAD, OR};
use crate::difficulty::gate_rewire::{hash, BOOL};
use crate::difficulty::gate_scan::{self, Maps, LOGIC_DIR, NAME_PROP};
use crate::error::{Error, Res};
use crate::gerudo_card as gc;
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const DEATHS: &[&str] = &["IsDeadNotDelay", "IsDeadPerforming", "IsDeathEventPlay", "IsPreDeath"];
pub const FIGHTS: &[&str] = &["IsBattle", "IsBattling"];
pub const AND: &str = "OperateAND";
const GROUP: &str = "AiGroup";
const MULTI: i16 = -100;
const MULTI_SZ: usize = 8;
const BOOL_OUT: usize = 4;

pub fn stand_in(out: &str) -> Option<&'static str> {
    if DEATHS.contains(&out) {
        return Some(DEAD);
    }
    FIGHTS.contains(&out).then_some(ALIVE)
}

pub fn raises(d: &Data, kind: &str, out: &str) -> Option<bool> {
    let k: &Kind = d.kind(kind)?;
    let base: Option<&Kind> = k.base.as_deref().and_then(|b| d.kind(b));
    let has: Option<&[String]> = k.outputs.as_deref().or_else(|| base.and_then(|b| b.outputs.as_deref()));
    Some(has.map_or(out == DEAD || out == ALIVE, |h| h.iter().any(|x| x == out)))
}

pub fn left_alone(a: &Ainb, rs: &[Reader], j: usize, to: &str) -> bool {
    let same = |o: &str| rs.iter().any(|r| r.node == j && r.out == o);
    to == DEAD && ((a.el_name(j) == OR && same(DEAD)) || (a.el_name(j) == AND && same(ALIVE)))
}

fn multi_at(x: &Input, a: &Ainb) -> std::ops::Range<usize> {
    if x.src > MULTI {
        return 0..0;
    }
    let at: usize = (MULTI - x.src) as usize;
    at..(at + x.plug.max(0) as usize).min(a.multi.len() / MULTI_SZ)
}

fn short(x: usize) -> Res<u16> {
    u16::try_from(x).ok().filter(|v| *v <= i16::MAX as u16).ok_or(Error::Format("enemy randomizer: too many elements in a room module"))
}

fn relink(a: &mut Ainb, j: usize, from: (usize, usize), to: (usize, usize)) -> Res<()> {
    let (fe, fp, te, tp): (u16, u16, u16, u16) = (short(from.0)?, short(from.1)?, short(to.0)?, short(to.1)?);
    for g in a.input_ids(j, BOOL) {
        let Some(x) = a.input(BOOL, g) else {
            continue;
        };
        let mut hit: bool = false;
        if x.src == fe as i16 && x.plug == fp as i16 {
            let at: usize = g * gc::BOOL_IN;
            a.ins[BOOL][at + 4..at + 6].copy_from_slice(&te.to_le_bytes());
            a.ins[BOOL][at + 6..at + 8].copy_from_slice(&tp.to_le_bytes());
            hit = true;
        }
        for m in multi_at(&x, a) {
            let e: &mut [u8] = &mut a.multi[m * MULTI_SZ..m * MULTI_SZ + 4];
            if e[..2] == fe.to_le_bytes() && e[2..] == fp.to_le_bytes() {
                e[..2].copy_from_slice(&te.to_le_bytes());
                e[2..].copy_from_slice(&tp.to_le_bytes());
                hit = true;
            }
        }
        if !hit || te == fe {
            continue;
        }
        let p = &mut a.params[j];
        let (n0, s0): (usize, usize) = (p.pl[0][0] as usize, p.pl[0][1] as usize);
        if let Some(l) = p.plugs[s0..s0 + n0].iter_mut().find(|l| l.a == u32::from(fe) && l.b == x.name) {
            l.a = u32::from(te);
        }
        let mut want: Vec<u16> = gc::queries(a, j);
        let q: u16 = gc::qpos(a, to.0)?;
        if !want.contains(&q) {
            want.push(q);
            gc::give_queries(a, j, &want)?;
        }
    }
    Ok(())
}

fn read_bit(a: &mut Ainb, i: usize, pos: usize) {
    let g: usize = (a.params[i].ioe[BOOL][2] as usize + pos) * BOOL_OUT;
    let on: bool = a.refs_to(i, BOOL).contains(&pos);
    let w: u32 = u32::from_le_bytes([a.outs[BOOL][g], a.outs[BOOL][g + 1], a.outs[BOOL][g + 2], a.outs[BOOL][g + 3]]);
    let w: u32 = if on { w | LINKED } else { w & !LINKED };
    a.outs[BOOL][g..g + 4].copy_from_slice(&w.to_le_bytes());
}

pub fn redirect(a: &mut Ainb, i: usize, out: &str, to: &str, shared: bool) -> Res<usize> {
    let names: Vec<(String, bool)> = a.out_names(i, BOOL);
    let at = |n: &str| names.iter().position(|o| o.0 == n);
    let (Some(f), Some(t)) = (at(out), at(to)) else {
        return Ok(0);
    };
    let rs: Vec<Reader> = a.readers(i);
    let mut nodes: Vec<usize> = rs.iter().filter(|r| r.k == BOOL && r.out == out).map(|r| r.node).collect();
    nodes.dedup();
    nodes.retain(|&j| !left_alone(a, &rs, j, to));
    if nodes.is_empty() {
        return Ok(0);
    }
    let new: (usize, usize) = if shared {
        let seed: String = format!("ootrr either {} {out} {to}", a.prop_str(i, NAME_PROP).unwrap_or(""));
        (gc::multi_node(a, gc::OR, &seed, &[(i, short(f)?), (i, short(t)?)])?, gc::TRUE_OUT as usize)
    } else {
        (i, t)
    };
    for &j in &nodes {
        relink(a, j, (i, f), new)?;
    }
    read_bit(a, i, f);
    read_bit(a, i, t);
    Ok(nodes.len())
}

pub fn patch(raw: &[u8], d: &Data, seats: &BTreeMap<String, (Vec<String>, bool)>) -> Res<Option<Vec<u8>>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let mut n: usize = 0;
    for (name, (kinds, held)) in seats {
        let Some(i) = element(&a, name) else {
            continue;
        };
        for out in crate::difficulty::gate_reads::reads(&a.readers(i)) {
            let Some(to) = stand_in(&out) else {
                continue;
            };
            let lacks = |k: &String| raises(d, k, &out) == Some(false);
            if kinds.iter().any(lacks) {
                n += redirect(&mut a, i, &out, to, *held || !kinds.iter().all(lacks))?;
            }
        }
    }
    if n == 0 {
        return Ok(None);
    }
    let new: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&new)?;
    if back.write()? != new || !crate::ainb::audit(&back).is_empty() {
        return Err(Error::Format("enemy randomizer: a room module with redirected reads does not read back"));
    }
    Ok(Some(new))
}

fn element(a: &Ainb, name: &str) -> Option<usize> {
    let hits: Vec<usize> = (0..a.els.len()).filter(|&i| a.prop_str(i, NAME_PROP) == Some(name)).collect();
    match hits.as_slice() {
        [i] => Some(*i),
        _ => None,
    }
}

type Graphs = BTreeMap<String, Option<Ainb>>;

fn graph<'a>(rf: &Romfs, seen: &'a mut Graphs, path: &str) -> Res<Option<&'a Ainb>> {
    if !seen.contains_key(path) {
        let a: Option<Ainb> = if rf.has(path)? { Some(Ainb::parse(&rf.read(path)?)?) } else { None };
        seen.insert(path.to_string(), a);
    }
    Ok(seen.get(path).and_then(|a| a.as_ref()))
}

fn text<'a>(n: &'a Node, k: &str) -> &'a str {
    n.get(k).and_then(|x| x.as_str()).unwrap_or("")
}

fn refs(g: &Node) -> &[Node] {
    g.get("References").and_then(|l| l.as_arr()).unwrap_or(&[])
}

fn seat(rf: &Romfs, seen: &mut Graphs, g: &Node, path: &str) -> Res<Option<(String, String)>> {
    let base: &str = text(g, "Logic").rsplit('/').next().unwrap_or("");
    let mut file: String = format!("{LOGIC_DIR}/{base}b");
    let mut head: String = String::new();
    let parts: Vec<&str> = path.split('/').collect();
    let Some((name, dirs)) = parts.split_last() else {
        return Ok(None);
    };
    for d in dirs {
        head = format!("{head}{d}/");
        let want: String = format!("{head}{GROUP}");
        let Some(x) = refs(g).iter().find(|x| text(x, "Path") == want) else {
            return Ok(None);
        };
        let Some(a) = graph(rf, seen, &file)? else {
            return Ok(None);
        };
        let Some(i) = element(a, text(x, NAME_PROP)) else {
            return Ok(None);
        };
        file = format!("{LOGIC_DIR}/{}.ainb", a.el_name(i));
    }
    Ok(graph(rf, seen, &file)?.and_then(|a| element(a, name)).map(|_| (file, name.to_string())))
}

pub fn changed(rf: &mut Romfs, have: Have, m: &Maps) -> Res<BTreeMap<(String, u64), String>> {
    let mut out: BTreeMap<(String, u64), String> = BTreeMap::new();
    for (map, fs) in &m.files {
        let Some(van) = m.acts.get(map) else {
            continue;
        };
        for f in fs.iter().filter(|f| have(f).is_some()) {
            let was: BTreeMap<u64, &str> = van.iter().filter(|a| gyaml(a).starts_with("Enemy_")).filter_map(|a| Some((hash_of(a)?, gyaml(a)))).collect();
            let y: Byml = Byml::parse(&raw(rf, have, f)?.0)?;
            for a in y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]) {
                if let Some(h) = hash_of(a) && was.get(&h).is_some_and(|w| *w != gyaml(a)) {
                    out.insert((map.clone(), h), gyaml(a).to_string());
                }
            }
        }
    }
    Ok(out)
}

pub type Seats = BTreeMap<String, BTreeMap<String, (Vec<String>, bool)>>;

pub fn seats(rf: &Romfs, m: &Maps, new: &BTreeMap<(String, u64), String>) -> Res<Seats> {
    let mut seen: Graphs = BTreeMap::new();
    let mut out: Seats = BTreeMap::new();
    let all: Vec<(&String, &Node, &Node, u64)> = m.groups.iter().flat_map(|(map, gs)| gs.iter().flat_map(move |g| refs(g).iter().filter_map(move |x| Some((map, g, x, hash(x.get("Reference"))?))))).collect();
    for (map, g, x, h) in &all {
        let Some(k) = new.get(&((*map).clone(), *h)) else {
            continue;
        };
        if let Some((file, name)) = seat(rf, &mut seen, g, text(x, "Path"))? {
            out.entry(file).or_default().entry(name).or_default().0.push(k.clone());
        }
    }
    for (map, g, x, h) in &all {
        if new.contains_key(&((*map).clone(), *h)) || !out.values().any(|s| s.contains_key(text(x, "Id"))) {
            continue;
        }
        if let Some((file, name)) = seat(rf, &mut seen, g, text(x, "Path"))?
            && let Some(s) = out.get_mut(&file).and_then(|s| s.get_mut(&name))
        {
            s.1 = true;
        }
    }
    Ok(out)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut out: Vec<Out> = Vec::new();
    let m: Maps = gate_scan::maps(rf)?;
    let new: BTreeMap<(String, u64), String> = changed(rf, have, &m)?;
    if new.is_empty() {
        return Ok(out);
    }
    let d: &Data = enemy_data::data()?;
    for (path, s) in seats(rf, &m, &new)? {
        let raw: Vec<u8> = match have(&path) {
            Some(b) => b,
            None => rf.read(&path)?,
        };
        if let Some(z) = patch(&raw, d, &s)? {
            out.push(Out { path, old: raw.len(), new: z.len(), z });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DARK: (&str, u64, &str) = ("WaterTemple", 0x4974202072beaec6, "Logic/WaterTemple_Level_Room_22_Prefab_84cd.logic.module.ainb");
    const OCTO: (&str, u64, &str) = ("InsideJabuJabuBelly", 0xe86cb93bc02db550, "Logic/Enemy_MiddleBoss_BigOcto_Prefab_076e.logic.module.ainb");
    const KNUCKLE: (&str, u64, &str) = ("SpiritTemple", 0x6e0f7c7c3a1593c4, "Logic/SpiritTemple_Level_Room_12_Prefab_036c.logic.module.ainb");
    const HOLE: &str = "Logic/HidingHole_Level_Hole_05_Prefab_2926.logic.module.ainb";

    fn open() -> Option<(Romfs, Maps)> {
        let root: String = std::env::var("OOTRR_ROMFS").ok()?;
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let m: Maps = gate_scan::maps(&mut rf).unwrap();
        Some((rf, m))
    }

    fn built(rf: &Romfs, m: &Maps, new: &[(&str, u64, &str)]) -> BTreeMap<String, Ainb> {
        let new: BTreeMap<(String, u64), String> = new.iter().map(|x| ((x.0.to_string(), x.1), x.2.to_string())).collect();
        let d: &Data = enemy_data::data().unwrap();
        let mut out: BTreeMap<String, Ainb> = BTreeMap::new();
        for (p, s) in seats(rf, m, &new).unwrap() {
            let raw: Vec<u8> = rf.read(&p).unwrap();
            if let Some(b) = patch(&raw, d, &s).unwrap() {
                assert!(patch(&b, d, &s).unwrap().is_none() || s.values().any(|x| x.1), "{p}: a second pass changes nothing");
                let a: Ainb = Ainb::parse(&b).unwrap();
                for i in 0..a.els.len() {
                    assert!(a.dropped_links(i).is_empty(), "{p} {i}");
                    let refs: Vec<usize> = a.refs_to(i, BOOL);
                    if a.prop_str(i, NAME_PROP).is_some_and(|n| s.contains_key(n)) {
                        for (pos, o) in a.out_names(i, BOOL).iter().enumerate() {
                            assert_eq!(o.1, refs.contains(&pos), "{p} {i} {}: the read bit", o.0);
                        }
                    }
                }
                out.insert(p, a);
            }
        }
        out
    }

    fn read_by(a: &Ainb, class: &str) -> Vec<(usize, String)> {
        let i: usize = a.find_els(class)[0];
        a.readers(i).into_iter().map(|r| (r.node, r.out)).collect()
    }

    #[test]
    fn dark_links_room_opens_on_any_kinds_death_and_nothing_else_moves() {
        let Some((rf, m)) = open() else { return };
        let was: Ainb = Ainb::parse(&rf.read(DARK.2).unwrap()).unwrap();
        let of: Vec<(usize, String)> = read_by(&was, "ActorLogicDarkLink");
        assert_eq!(of, vec![(100, "Dead".to_string()), (1, "IsDeathEventPlay".to_string()), (72, "IsBattling".to_string())].into_iter().collect::<std::collections::BTreeSet<(usize, String)>>().into_iter().collect::<Vec<(usize, String)>>());
        let out: BTreeMap<String, Ainb> = built(&rf, &m, &[(DARK.0, DARK.1, "Enemy_Keese")]);
        assert_eq!(out.keys().map(|k| k.as_str()).collect::<Vec<&str>>(), vec![DARK.2]);
        let now: &Ainb = &out[DARK.2];
        assert_eq!(read_by(now, "ActorLogicDarkLink"), vec![(1, "Dead".to_string()), (72, "Logic_Alive".to_string()), (100, "Dead".to_string())]);
        assert_eq!(now.els, was.els);
        assert_eq!(now.params.iter().map(|p| &p.plugs).collect::<Vec<_>>(), was.params.iter().map(|p| &p.plugs).collect::<Vec<_>>());
        for i in 0..was.els.len() {
            if was.el_name(i) != "ActorLogicDarkLink" {
                assert_eq!(now.out_names(i, BOOL), was.out_names(i, BOOL), "{i}");
                assert_eq!(now.readers(i), was.readers(i), "{i}");
            }
        }
    }

    #[test]
    fn big_octos_exit_waits_on_any_kinds_death_and_the_turning_reads_stay() {
        let Some((rf, m)) = open() else { return };
        let out: BTreeMap<String, Ainb> = built(&rf, &m, &[(OCTO.0, OCTO.1, "Enemy_Keese")]);
        assert_eq!(out.keys().map(|k| k.as_str()).collect::<Vec<&str>>(), vec![OCTO.2]);
        let a: &Ainb = &out[OCTO.2];
        assert_eq!(read_by(a, "ActorLogicEnemyMiddleBossBigOcto"), vec![(19, "Rotate".to_string()), (20, "ReverseRotate".to_string()), (21, "Dead".to_string()), (21, "IsDeathEventPlay".to_string())]);
        assert_eq!((a.el_name(21), a.readers(21).into_iter().map(|r| (r.node, r.out)).collect::<Vec<(usize, String)>>()), (OR, vec![(18, "True".to_string())]), "the boss stage in the dream world stands on the same node");
        assert!(a.params[18].plugs.iter().any(|l| l.a == 21) && !a.params[18].plugs.iter().any(|l| l.a == 0), "{:?}", a.params[18].plugs);
        assert!(gc::queries(a, 18).contains(&gc::qpos(a, 21).unwrap()));
    }

    #[test]
    fn a_kind_that_raises_the_output_keeps_the_module_and_one_that_does_not_gets_the_stand_in() {
        let Some((rf, m)) = open() else { return };
        assert!(built(&rf, &m, &[(KNUCKLE.0, KNUCKLE.1, "Enemy_Keese")]).is_empty());
        let out: BTreeMap<String, Ainb> = built(&rf, &m, &[(KNUCKLE.0, KNUCKLE.1, "Enemy_Wolfos")]);
        let a: &Ainb = &out[KNUCKLE.2];
        let i: usize = element(a, "Enemy_IronKnuckle_Silver_2a32").unwrap();
        assert!(a.readers(i).iter().any(|r| r.node == 32 && r.out == ALIVE));
        assert!(built(&rf, &m, &[]).is_empty());
        assert!(built(&rf, &m, &[(DARK.0, DARK.1, "Enemy_NotInTheData")]).is_empty());
    }

    #[test]
    fn a_node_both_ages_share_takes_either_output_until_every_enemy_on_it_lacks_the_old_one() {
        let Some((rf, m)) = open() else { return };
        let child: (&str, u64, &str) = ("HyruleField_Child", 0xc377414e21712d70, "Enemy_Keese");
        let adult: (&str, u64, &str) = ("HyruleField_Adult", 0x647526c5a3969bd4, "Enemy_Keese");
        let was: Ainb = Ainb::parse(&rf.read(HOLE).unwrap()).unwrap();
        let one: BTreeMap<String, Ainb> = built(&rf, &m, &[child]);
        let a: &Ainb = &one[HOLE];
        let i: usize = element(a, "Enemy_ReDead_c478").unwrap();
        assert_eq!(a.els.len(), was.els.len() + 1);
        let or: usize = was.els.len();
        assert_eq!(a.el_name(or), OR);
        let by: Vec<(usize, String)> = a.readers(i).into_iter().map(|r| (r.node, r.out)).collect();
        assert!(by.contains(&(or, DEAD.to_string())) && by.contains(&(or, "IsDeadNotDelay".to_string())) && by.contains(&(25, "IsDeadNotDelay".to_string())), "{by:?}");
        assert!(!by.iter().any(|r| (r.0 == 19 || r.0 == 22) && r.1 == "IsDeadNotDelay"));
        assert_eq!(a.readers(or).into_iter().map(|r| (r.node, r.out)).collect::<Vec<(usize, String)>>(), vec![(19, "True".to_string()), (22, "True".to_string())]);
        for j in [19, 22] {
            let old: Vec<u32> = was.params[j].plugs.iter().map(|p| p.a).collect();
            let new: Vec<u32> = a.params[j].plugs.iter().map(|p| p.a).collect();
            println!("{j}: plugs {old:?} -> {new:?}, queries {:?} -> {:?}", gc::queries(&was, j), gc::queries(a, j));
        }
        let both: BTreeMap<String, Ainb> = built(&rf, &m, &[child, adult]);
        let b: &Ainb = &both[HOLE];
        assert_eq!(b.els.len(), was.els.len());
        let i: usize = element(b, "Enemy_ReDead_c478").unwrap();
        assert!(b.readers(i).iter().all(|r| r.out != "IsDeadNotDelay" || r.node == 25));
    }

    #[test]
    fn every_in_scope_placement_turned_into_a_keese_keeps_no_unanswered_death_read() {
        let Some((rf, m)) = open() else { return };
        let d: &Data = enemy_data::data().unwrap();
        let mut lines: Vec<String> = Vec::new();
        for p in d.placements.iter().filter(|p| p.scope == enemy_data::Scope::Enemy && p.can_be_swapped && p.kind != "Enemy_Keese") {
            let Some(h) = p.hash else { continue };
            for map in m.acts.iter().filter(|(_, l)| l.iter().any(|a| hash_of(a) == Some(h))).map(|x| x.0) {
                let new: BTreeMap<(String, u64), String> = BTreeMap::from([((map.clone(), h), "Enemy_Keese".to_string())]);
                for (path, s) in seats(&rf, &m, &new).unwrap() {
                    let raw: Vec<u8> = rf.read(&path).unwrap();
                    let was: Ainb = Ainb::parse(&raw).unwrap();
                    let name: &String = s.keys().next().unwrap();
                    let i: usize = element(&was, name).unwrap();
                    let z: Option<Vec<u8>> = patch(&raw, d, &s).unwrap();
                    let now: Ainb = Ainb::parse(z.as_deref().unwrap_or(&raw)).unwrap();
                    for r in was.readers(i).iter().filter(|r| ![DEAD, ALIVE].contains(&r.out.as_str()) && raises(d, "Enemy_Keese", &r.out) == Some(false)) {
                        let kept: bool = now.readers(i).contains(r);
                        let alone: bool = stand_in(&r.out).is_some_and(|t| left_alone(&was, &was.readers(i), r.node, t));
                        assert!(stand_in(&r.out).is_none() || alone || !kept, "{} {}", p.id, r.out);
                        let what: &str = if !kept { "redirected" } else if alone { "already takes Dead" } else { "no stand-in" };
                        lines.push(format!("{map} room {:?} {} {} {} -> {}#{}: {what}{}", p.room, p.kind, p.id, r.out, was.el_name(r.node), r.node, if s[name].1 { " (shared)" } else { "" }));
                    }
                }
            }
        }
        println!("{}", lines.join("\n"));
        assert!(lines.iter().any(|l| l.contains("redirected")));
    }

    #[test]
    fn the_stand_ins_go_by_name_and_a_turning_or_waiting_output_has_none() {
        for o in DEATHS {
            assert_eq!(stand_in(o), Some(DEAD));
        }
        for o in FIGHTS {
            assert_eq!(stand_in(o), Some(ALIVE));
        }
        for o in ["Rotate", "ReverseRotate", "IsDelete", "IsSleep", "IsNotBattle", "IsWaitState", DEAD, ALIVE] {
            assert_eq!(stand_in(o), None, "{o}");
        }
        let d: &Data = enemy_data::data().unwrap();
        assert_eq!(raises(d, "Enemy_Keese", "IsBattle"), Some(true));
        assert_eq!(raises(d, "Enemy_Keese", "IsDeathEventPlay"), Some(false));
        assert_eq!(raises(d, "Enemy_Nowhere", DEAD), None);
    }
}
