use std::collections::BTreeMap as BM;

use crate::byml::{Byml, Node};
use crate::compass_tracker::pins::places::{vec3, At};
use crate::compass_tracker::pins::{instance, show_flag, tally_flag, tally_instance, Plan, Spot, WHO};
use crate::error::{Error as E, Res};
use crate::slice::dungeon_items::MAP_DUNGEONS;

pub type Place = (String, Option<usize>, At);

pub const DOOR_POOL: usize = 100;
pub const COLLECT_POOL: usize = 50;
pub const FLOOR: &str = "Floor";
pub const DOOR: &str = "Door";
pub const HEART: &str = "CollectHeart";
pub const SIGN: &str = "CollectSign";
pub const CHEST: &str = "TBox";
pub const COLOSSUS: [&str; 2] = ["DesertColossus_Child", "DesertColossus_Adult"];
const MARKS: [&str; 5] = [DOOR, CHEST, SIGN, "EntranceAnchor", "Facility"];
const BOSS: &str = "IsBossRoom";
const TYPE_FLAG: i32 = 2;
const SLACK: f32 = 0.01;
const PIT: f32 = 2.0;
const CLEAR: f32 = 4.0;

pub fn rows<'a>(n: &'a Node, k: &str) -> &'a [Node] {
    n.get(k).and_then(Node::as_arr).unwrap_or(&[])
}

fn rows_mut<'a>(n: &'a mut Node, k: &str) -> Res<&'a mut Vec<Node>> {
    if n.get(k).is_none() {
        n.set(k, Node::Arr(Vec::new()));
    }
    n.get_mut(k).and_then(Node::as_arr_mut).ok_or_else(|| E::Msg(format!("{WHO}: {k} is not a list")))
}

pub fn maps(y: &Byml) -> Res<&[(String, Node)]> {
    match &y.root {
        Node::Map(m) => Ok(m),
        _ => Err(E::Msg(format!("{WHO}: the map table is not a map"))),
    }
}

pub fn id_of(r: &Node) -> Option<u64> {
    match r.get("InstanceID")? {
        Node::U64(v) => Some(*v),
        Node::I64(v) => Some(*v as u64),
        Node::U32(v) => Some(u64::from(*v)),
        Node::I32(v) => Some(u64::from(*v as u32)),
        _ => None,
    }
}

fn parts(map: &Node) -> impl Iterator<Item = &Node> {
    std::iter::once(map).chain(rows(map, FLOOR))
}

pub fn door_ids(y: &Byml) -> Res<Vec<u64>> {
    Ok(maps(y)?.iter().flat_map(|(_, m)| parts(m)).flat_map(|p| rows(p, DOOR)).filter_map(id_of).collect())
}

pub fn converted(map: &str) -> bool {
    MAP_DUNGEONS.contains(&map) || COLOSSUS.contains(&map)
}

pub fn chests(y: &Byml) -> Res<Vec<(u64, Place)>> {
    let mut out: Vec<(u64, Place)> = Vec::new();
    for (name, m) in maps(y)? {
        for (i, part) in parts(m).enumerate() {
            for r in rows(part, CHEST) {
                let (Some(id), Some(at)) = (id_of(r), vec3(r.get("Trans"))) else {
                    return Err(E::Msg(format!("{WHO}: a chest of {name} has no number or place")));
                };
                out.push((id, (name.clone(), i.checked_sub(1), at)));
            }
        }
    }
    Ok(out)
}

pub fn heart_spots(y: &Byml) -> Res<BM<String, Vec<(String, At)>>> {
    let mut out: BM<String, Vec<(String, At)>> = BM::new();
    for (name, m) in maps(y)? {
        for r in rows(m, HEART).iter().chain(rows(m, "CollectHeartAll")) {
            let (Some(f), Some(at)) = (r.get("GameDataHashName").and_then(Node::as_str).filter(|f| !f.is_empty()), vec3(r.get("Trans"))) else { continue };
            let v: &mut Vec<(String, At)> = out.entry(f.to_string()).or_default();
            if !v.iter().any(|x| x.0 == *name) {
                v.push((name.clone(), at));
            }
        }
    }
    Ok(out)
}

pub fn room(map: &Node) -> usize {
    let floors: &[Node] = rows(map, FLOOR);
    if floors.is_empty() {
        COLLECT_POOL / 2
    } else {
        DOOR_POOL.saturating_sub(floors.iter().map(|f| rows(f, DOOR).len()).sum())
    }
}

pub fn tallies(map: &Node) -> usize {
    let floors: &[Node] = rows(map, FLOOR);
    if floors.is_empty() { room(map) } else { COLLECT_POOL.saturating_sub(floors.iter().map(|f| rows(f, HEART).len()).sum()) }
}

fn low(f: &Node) -> f32 {
    match f.get("TransY") {
        Some(Node::F32(v)) => *v,
        _ => f32::MAX,
    }
}

fn marks(f: &Node) -> Vec<At> {
    MARKS.iter().flat_map(|k| rows(f, k)).filter_map(|r| vec3(r.get("Trans"))).collect()
}

fn gap(a: At, b: At) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

pub fn floor_of(map: &Node, at: At) -> Option<usize> {
    let floors: &[Node] = rows(map, FLOOR);
    if floors.is_empty() {
        return None;
    }
    let main: usize = floors.iter().rposition(|f| low(f) <= at[1] + SLACK).unwrap_or(0);
    let near = |i: usize| marks(&floors[i]).into_iter().map(|m| gap(m, at)).fold(f32::MAX, f32::min);
    let below: Option<usize> = main.checked_sub(1).filter(|i| marks(&floors[*i]).iter().any(|m| m[1] >= at[1]));
    let above: Option<usize> = floors.get(main + 1).filter(|f| low(f) - at[1] <= PIT).map(|_| main + 1);
    Some(below.filter(|i| near(*i) < near(main)).or(above.filter(|i| near(*i) * CLEAR < near(main))).unwrap_or(main))
}

fn base(y: &Byml, k: &str, fits: impl Fn(&Node) -> bool) -> Res<Node> {
    maps(y)?.iter().flat_map(|(_, m)| parts(m)).flat_map(|p| rows(p, k)).find(|r| fits(r)).cloned().ok_or_else(|| E::Msg(format!("{WHO}: no {k} row to copy, the game files differ")))
}

fn trans(at: At) -> Node {
    Node::Arr(at.into_iter().map(Node::F32).collect())
}

fn door(base: &Node, s: &Spot) -> Node {
    let mut r: Node = base.clone();
    r.set("ChainLockHash", Node::U64(0));
    r.set("InstanceID", Node::U64(instance(s)));
    r.set(BOSS, Node::Bool(true));
    r.set("IsChainLocked", Node::Bool(true));
    r.set("Rotate", trans([0.0; 3]));
    r.set("Trans", trans(s.at));
    r
}

fn heart(base: &Node, s: &Spot, unseen: bool) -> Node {
    let (flag, id): (String, u64) = if unseen { (tally_flag(s.pin, s.floor.is_some()), tally_instance(s)) } else { (show_flag(s.pin), instance(s)) };
    let mut r: Node = base.clone();
    r.set("ActorHash", Node::U64(0));
    r.set("GameDataHashName", Node::Str(flag));
    r.set("InstanceID", Node::U64(id));
    r.set("IsInvisible", Node::Bool(unseen));
    r.set("Trans", trans(s.at));
    r
}

fn clear_key(m: &mut Node, key: &str) -> Res<()> {
    if m.get(key).is_some() {
        rows_mut(m, key)?.clear();
    }
    if m.get(FLOOR).is_some() {
        rows_mut(m, FLOOR)?.iter_mut().filter_map(|f| f.get_mut(key)).filter_map(Node::as_arr_mut).for_each(Vec::clear);
    }
    Ok(())
}

fn clear(m: &mut Node) -> Res<()> {
    clear_key(m, CHEST)
}

pub fn patch(raw: &[u8], p: &Plan) -> Res<Vec<u8>> {
    if p.spots.is_empty() {
        return Ok(raw.to_vec());
    }
    let mut y: Byml = Byml::parse(raw)?;
    let locked: Node = base(&y, DOOR, |r| r.get("IsChainLocked") == Some(&Node::Bool(true)))?;
    let shown: Node = base(&y, HEART, |r| r.get("Type") == Some(&Node::I32(TYPE_FLAG)))?;
    let Node::Map(all) = &mut y.root else {
        return Err(E::Msg(format!("{WHO}: the map table is not a map")));
    };
    for (name, m) in all.iter_mut() {
        if !rows(m, FLOOR).is_empty() {
            for f in rows_mut(m, FLOOR)? {
                rows_mut(f, DOOR)?.iter_mut().filter(|r| r.get(BOSS) == Some(&Node::Bool(true))).for_each(|r| {
                    r.set(BOSS, Node::Bool(false));
                });
            }
        }
        if converted(name) {
            clear(m)?;
        }
        clear_key(m, SIGN)?;
        clear_key(m, "CollectSignAll")?;
        let own: Vec<&Spot> = p.spots.iter().filter(|s| s.map == *name).collect();
        let counted: usize = own.iter().filter(|s| s.counted).count();
        if own.len() > room(m) || counted > tallies(m) {
            return Err(E::Msg(format!("{WHO}: {name} has {} pins and {counted} counted, and room for {} and {}", own.len(), room(m), tallies(m))));
        }
        if rows(m, FLOOR).is_empty() {
            if m.get(HEART).is_some() || !own.is_empty() {
                let unseen = own.iter().filter(|s| s.counted).map(|s| heart(&shown, s, true));
                *rows_mut(m, HEART)? = own.iter().map(|s| heart(&shown, s, false)).chain(unseen).collect();
            }
            continue;
        }
        for s in own {
            let f: &mut Node = s.floor.and_then(|i| rows_mut(m, FLOOR).ok()?.get_mut(i)).ok_or_else(|| E::Msg(format!("{WHO}: {name} lacks a floor")))?;
            rows_mut(f, DOOR)?.push(door(&locked, s));
            if s.counted {
                rows_mut(f, HEART)?.push(heart(&shown, s, true));
            }
        }
    }
    y.write()
}
