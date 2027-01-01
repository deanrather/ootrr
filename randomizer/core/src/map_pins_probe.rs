use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::fs;
use std::path::Path as P;

use crate::ap::saved;
use crate::bool_exp::{self as bx, tok, OP_AND, OP_BOOL, OP_NOT};
use crate::byml::{Byml, Node};
use crate::chest_slot as slot;
use crate::error::{Error as E, Res};
use crate::flags::hash_name;
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::{self, align, Rst};
use crate::staging::{rewrite, Out};
use crate::tex::bntx::{self, Tex};
use crate::title_logo::repack;
use crate::world_map_fog::FILE as ICONS;

pub const MAP_PARAM: &str = "Banc/BancBasedResource/MapParam.byml.zs";
pub const DUNGEON: &str = "InsideJabuJabuBelly";
pub const VILLAGE: &str = "KakarikoVillage_Child";
pub const DOOR_OPEN: &str = "IsChainLockDoorOpen";
pub const COMPASS: &str = "Ootrr_Probe_KakCompass";
const WHO: &str = "map pins probe";
const HEADROOM: u64 = 0x400;
const DOOR_POOL: usize = 100;
const COLLECT_POOL: usize = 50;
const TYPE_FLAG: i32 = 2;

pub const SWAPS: [(&str, &str); 4] = [
    ("MapIconTreasure_00", "MapIconDoor_02"),
    ("MapIconTreasureSh_00", "MapIconDoorSh_02"),
    ("MapIconTreasure_00", "MapIconCollectHeartPieceCheck_00"),
    ("MapIconTreasureSh_00", "MapIconCollectHeartPieceCheckSh_00"),
];

const B1: [[f32; 3]; 40] = [
    [-31.0, 85.9, -96.0],
    [-41.0, 84.9, -92.0],
    [-11.0, 84.9, -91.0],
    [5.0, 82.5, -90.0],
    [22.0, 82.8, -83.0],
    [-2.0, 80.0, -82.0],
    [-22.0, 85.4, -81.0],
    [-9.0, 84.8, -78.0],
    [17.0, 82.3, -78.0],
    [32.0, 78.6, -78.0],
    [2.0, 80.0, -76.0],
    [25.0, 78.6, -74.0],
    [9.0, 81.8, -73.0],
    [1.0, 80.0, -69.0],
    [-22.0, 82.5, -68.0],
    [-6.0, 88.2, -66.0],
    [20.0, 77.5, -66.0],
    [28.0, 77.5, -66.0],
    [35.0, 87.6, -64.0],
    [-30.0, 80.4, -63.0],
    [-15.0, 82.8, -63.0],
    [-38.0, 82.5, -59.0],
    [-20.0, 82.5, -57.0],
    [-28.0, 82.1, -56.0],
    [27.0, 74.5, -55.0],
    [34.0, 77.6, -51.0],
    [-3.0, 81.6, -50.0],
    [5.0, 84.3, -50.0],
    [-27.0, 82.5, -48.0],
    [21.0, 77.6, -48.0],
    [-19.0, 74.1, -47.0],
    [14.0, 78.0, -46.0],
    [30.0, 77.7, -45.0],
    [-9.0, 73.7, -44.0],
    [-1.0, 85.6, -42.0],
    [8.0, 84.3, -41.0],
    [-25.0, 81.2, -39.0],
    [-16.0, 73.6, -36.0],
    [24.0, 83.4, -36.0],
    [2.0, 84.4, -34.0],
];

const F1: [[f32; 3]; 20] = [
    [4.3, 92.0, -197.7],
    [-33.9, 95.0, -184.1],
    [-24.8, 93.6, -183.6],
    [30.6, 95.6, -179.1],
    [3.5, 91.7, -160.2],
    [-13.2, 91.8, -154.0],
    [1.0, 92.3, -150.4],
    [-7.3, 92.3, -146.4],
    [1.6, 91.9, -141.5],
    [7.7, 92.3, -141.3],
    [-7.6, 92.4, -131.6],
    [0.8, 93.3, -94.1],
    [-4.0, 92.8, -83.8],
    [-15.4, 90.3, -82.9],
    [4.8, 92.8, -82.7],
    [-0.5, 91.1, -77.1],
    [0.8, 92.8, -70.8],
    [2.5, 92.8, -49.8],
    [-3.5, 92.9, -46.0],
    [-0.3, 90.0, -14.7],
];

const KAKARIKO: [[f32; 3]; 12] = [
    [-46.8, 105.2, 117.6],
    [5.6, 130.2, 41.4],
    [-47.6, 108.7, 90.1],
    [-2.0, 87.7, 67.6],
    [-105.2, 97.5, 57.0],
    [-41.0, 109.5, -6.1],
    [-26.8, 79.6, 12.4],
    [-68.1, 99.3, 82.2],
    [-15.0, 102.3, 93.7],
    [-56.9, 109.9, -16.0],
    [-16.6, 103.2, 30.7],
    [-58.0, 96.7, 33.1],
];

pub fn door_flag(i: usize) -> String {
    format!("Ootrr_Probe_Door_{i:02}")
}

pub fn show_flag(i: usize) -> String {
    format!("Ootrr_Probe_KakShow_{i:02}")
}

pub fn done_flag(i: usize) -> String {
    format!("Ootrr_Probe_KakDone_{i:02}")
}

pub fn instance(name: &str) -> u64 {
    (u64::from(hash_name(name)) << 32) | u64::from(hash_name(&format!("{name}.InstanceID")))
}

fn lost(what: &str) -> E {
    E::Msg(format!("{WHO}: {what} is missing, the game files differ"))
}

fn vec3(p: [f32; 3]) -> Node {
    Node::Arr(p.into_iter().map(Node::F32).collect())
}

fn rows<'a>(n: &'a mut Node, k: &str) -> Res<&'a mut Vec<Node>> {
    n.get_mut(k).and_then(Node::as_arr_mut).ok_or_else(|| lost(k))
}

fn count(n: &Node, k: &str) -> usize {
    n.get(k).and_then(Node::as_arr).map_or(0, <[Node]>::len)
}

fn doors(m: &Node) -> impl Iterator<Item = &Node> {
    let floors: &[Node] = m.get("Floor").and_then(Node::as_arr).unwrap_or(&[]);
    floors.iter().flat_map(|f| f.get("Door").and_then(Node::as_arr).unwrap_or(&[]))
}

fn id_of(r: &Node) -> Option<u64> {
    match r.get("InstanceID")? {
        Node::U64(v) => Some(*v),
        Node::I64(v) => Some(*v as u64),
        Node::U32(v) => Some(u64::from(*v)),
        Node::I32(v) => Some(u64::from(*v as u32)),
        _ => None,
    }
}

pub fn door_ids(y: &Byml) -> Vec<u64> {
    match &y.root {
        Node::Map(m) => m.iter().flat_map(|(_, v)| doors(v)).filter_map(id_of).collect(),
        _ => Vec::new(),
    }
}

fn add_doors(y: &mut Byml) -> Res<()> {
    let mut seen: BS<u64> = door_ids(y).into_iter().collect();
    let map: &mut Node = y.root.get_mut(DUNGEON).ok_or_else(|| lost(DUNGEON))?;
    let base: Node = doors(map).next().cloned().ok_or_else(|| lost("Door"))?;
    let total: usize = doors(map).count() + B1.len() + F1.len();
    if total > DOOR_POOL {
        return Err(E::Msg(format!("{WHO}: {DUNGEON} would hold {total} doors, the game keeps {DOOR_POOL}")));
    }
    let floors: &mut Vec<Node> = rows(map, "Floor")?;
    let spots: Vec<(usize, [f32; 3])> = B1.iter().map(|p| (0, *p)).chain(F1.iter().map(|p| (1, *p))).collect();
    for (i, (floor, at)) in spots.into_iter().enumerate() {
        let id: u64 = instance(&door_flag(i));
        if !seen.insert(id) {
            return Err(E::Msg(format!("{WHO}: the door number {id} is taken")));
        }
        let mut r: Node = base.clone();
        r.set("ChainLockHash", Node::U64(0));
        r.set("InstanceID", Node::U64(id));
        r.set("IsBossRoom", Node::Bool(true));
        r.set("IsChainLocked", Node::Bool(true));
        r.set("Rotate", vec3([0.0; 3]));
        r.set("Trans", vec3(at));
        rows(floors.get_mut(floor).ok_or_else(|| lost("Floor"))?, "Door")?.push(r);
    }
    Ok(())
}

fn add_hearts(y: &mut Byml) -> Res<()> {
    let map: &mut Node = y.root.get_mut(VILLAGE).ok_or_else(|| lost(VILLAGE))?;
    let total: usize = KAKARIKO.len() + count(map, "CollectSign");
    if total > COLLECT_POOL {
        return Err(E::Msg(format!("{WHO}: {VILLAGE} would hold {total} collect pins, the game keeps {COLLECT_POOL}")));
    }
    let list: &mut Vec<Node> = rows(map, "CollectHeart")?;
    let base: Node = list.iter().find(|r| r.get("Type") == Some(&Node::I32(TYPE_FLAG))).cloned().ok_or_else(|| lost("CollectHeart of type 2"))?;
    *list = KAKARIKO
        .iter()
        .enumerate()
        .map(|(i, at)| {
            let name: String = show_flag(i);
            let mut r: Node = base.clone();
            r.set("InstanceID", Node::U64(instance(&name)));
            r.set("GameDataHashName", Node::Str(name));
            r.set("IsInvisible", Node::Bool(false));
            r.set("Trans", vec3(*at));
            r
        })
        .collect();
    Ok(())
}

pub fn edit_map(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    add_doors(&mut y)?;
    add_hearts(&mut y)?;
    y.write()
}

pub fn edit_list(raw: &[u8], vanilla: &[u64]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let n: usize = B1.len() + F1.len();
    let pins: Vec<String> = (0..n).map(door_flag).collect();
    let bools: Vec<String> = pins.iter().cloned().chain([COMPASS.to_string()]).chain((0..KAKARIKO.len()).map(done_flag)).collect();
    saved::add_bools(&mut y, &bools)?;
    let ids: Vec<u64> = pins.iter().map(|p| instance(p)).collect();
    let names: BM<u32, String> = slot::names_of(vanilla.iter().chain(&ids).copied());
    for (id, p) in ids.iter().zip(&pins) {
        if slot::flag_in(&y, DOOR_OPEN, *id).is_some() {
            return Err(E::Msg(format!("{WHO}: the door number {id} already has a flag")));
        }
        slot::add_in(&mut y, DOOR_OPEN, *id, hash_name(p), &names)?;
    }
    let read = |s: &str| -> Node { tok(OP_BOOL, Some(u64::from(hash_name(s)))) };
    let exps: Vec<(String, Vec<Node>)> =
        (0..KAKARIKO.len()).map(|i| (show_flag(i), vec![read(COMPASS), read(&done_flag(i)), tok(OP_NOT, None), tok(OP_AND, None)])).collect();
    bx::add(&mut y, &exps, WHO)?;
    y.write()
}

fn tex<'a>(ts: &'a [Tex], name: &str) -> Res<&'a Tex> {
    bntx::find(ts, name).ok_or_else(|| lost(name))
}

pub fn edit_icons(raw: &[u8]) -> Res<Vec<u8>> {
    let ts: Vec<Tex> = bntx::parse(raw)?;
    let mut out: Vec<u8> = raw.to_vec();
    for (from, to) in SWAPS {
        let (a, b): (&Tex, &Tex) = (tex(&ts, from)?, tex(&ts, to)?);
        if (a.fmt, a.w, a.h, a.gobs, a.size, a.comp) != (b.fmt, b.w, b.h, b.gobs, b.size, b.comp) {
            return Err(E::Msg(format!("{WHO}: {from} and {to} are not laid out alike")));
        }
        let px: &[u8] = raw.get(a.off..a.off + a.size).ok_or(E::Format("map pins probe: a picture leaves the file"))?;
        out.get_mut(b.off..b.off + b.size).ok_or(E::Format("map pins probe: a picture leaves the file"))?.copy_from_slice(px);
    }
    Ok(out)
}

fn resize(t: &mut Rst, o: &Out) -> Res<u32> {
    let cur: u32 = t.get(&o.path).ok_or_else(|| E::Msg(format!("{WHO}: {} has no size entry", o.path)))?;
    let want: u64 = u64::from(cur) + align(o.new as u64).saturating_sub(align(o.old as u64)) + HEADROOM;
    let n: u32 = u32::try_from(want).map_err(|_| E::Format("map pins probe: a size entry does not fit"))?;
    t.set_size(&o.path, n)?;
    Ok(n)
}

pub fn stage(rf: &mut Romfs) -> Res<(Vec<Out>, Rst)> {
    let vanilla: Vec<u64> = door_ids(&rf.read_byml(MAP_PARAM)?);
    let src: Vec<u8> = rf.read(ICONS)?;
    let raw: Vec<u8> = rf.zs.decompress(&src)?;
    let pics: Vec<u8> = edit_icons(&raw)?;
    let icons: Out = Out { path: ICONS.to_string(), z: repack(&src, &pics)?, old: raw.len(), new: pics.len() };
    let outs: Vec<Out> = vec![rewrite(rf, MAP_PARAM, edit_map)?, rewrite(rf, slot::LIST, |raw| edit_list(raw, &vanilla))?, icons];
    let mut t: Rst = rsizetable::load(rf)?;
    for o in &outs {
        resize(&mut t, o)?;
    }
    Ok((outs, t))
}

pub fn build(root: &P, out: &P) -> Res<String> {
    if out.join("romfs").exists() {
        return Err(E::Msg(format!("{WHO}: {} already holds a mod, give an empty folder", out.display())));
    }
    let mut rf: Romfs = Romfs::open(root)?;
    let (outs, t): (Vec<Out>, Rst) = stage(&mut rf)?;
    let pk: Pack = Pack { root: out.to_path_buf(), work: out.to_path_buf() };
    let mut report: String = String::new();
    for o in &outs {
        pk.write_romfs(&o.path, &o.z)?;
        report.push_str(&format!("{}: {} -> {} bytes\n", o.path, o.old, o.new));
    }
    pk.write_romfs(rsizetable::TABLE_PATH, &t.to_zs()?)?;
    fs::write(out.join("mod.toml"), "name = \"probe-map-pins-v1\"\nversion = \"0.1.0\"\n")?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bool_exp::row_hash;

    fn list<'a>(y: &'a Byml, k: &str) -> &'a [Node] {
        y.root.get("Data").and_then(|d| d.get(k)).and_then(Node::as_arr).unwrap()
    }

    fn hashes(y: &Byml, k: &str) -> BS<u64> {
        list(y, k).iter().filter_map(row_hash).collect()
    }

    fn strings(r: &Node, k: &str) -> String {
        r.get(k).and_then(Node::as_str).unwrap().to_string()
    }

    fn gap(ps: &[[f32; 3]]) -> f32 {
        let mut out: f32 = f32::MAX;
        for (i, a) in ps.iter().enumerate() {
            for b in &ps[..i] {
                out = out.min((a[0] - b[0]).hypot(a[2] - b[2]));
            }
        }
        out
    }

    #[test]
    fn the_probe_pins_stand_apart() {
        assert!(gap(&B1) > 6.0, "{}", gap(&B1));
        assert!(gap(&F1) > 3.0, "{}", gap(&F1));
        assert!(gap(&KAKARIKO) > 15.0, "{}", gap(&KAKARIKO));
    }

    #[test]
    fn the_probe_files_read_back_and_every_pin_reaches_its_flag() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack/ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no game files, set OOTRR_ROMFS");
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let (outs, t): (Vec<Out>, Rst) = stage(&mut rf).unwrap();
        let before: Rst = rsizetable::load(&mut rf).unwrap();
        let raws: Vec<Vec<u8>> = outs.iter().map(|o| rf.zs.decompress(&o.z).unwrap()).collect();
        for (o, raw) in outs.iter().zip(&raws) {
            assert_eq!(raw.len(), o.new, "{}", o.path);
            let grown: u64 = u64::from(t.get(&o.path).unwrap() - before.get(&o.path).unwrap());
            assert!(grown >= HEADROOM + (o.new as u64).saturating_sub(align(o.old as u64)), "{} {grown}", o.path);
        }
        let map: Byml = Byml::parse(&raws[0]).unwrap();
        let data: Byml = Byml::parse(&raws[1]).unwrap();
        assert_eq!(Byml::parse(&map.write().unwrap()).unwrap(), map);
        assert_eq!(Byml::parse(&data.write().unwrap()).unwrap(), data);

        let old: Byml = rf.read_byml(MAP_PARAM).unwrap();
        let was: BS<u64> = door_ids(&old).into_iter().collect();
        let floors: &[Node] = map.root.get(DUNGEON).and_then(|m| m.get("Floor")).and_then(Node::as_arr).unwrap();
        let fresh = |f: &Node| -> Vec<Node> { f.get("Door").and_then(Node::as_arr).unwrap().iter().filter(|r| !was.contains(&id_of(r).unwrap())).cloned().collect() };
        let added: Vec<Vec<Node>> = floors.iter().map(fresh).collect();
        assert_eq!(added.iter().map(Vec::len).collect::<Vec<usize>>(), [40, 20, 0]);
        let bools: BS<u64> = hashes(&data, "Bool");
        let want: u32 = hash_name(DOOR_OPEN);
        let open: &Node = list(&data, "Struct").iter().find(|s| row_hash(s) == Some(u64::from(want))).unwrap();
        let members: &[Node] = open.get("DefaultValue").and_then(Node::as_arr).unwrap();
        let mut ids: BS<u64> = BS::new();
        for (i, r) in added.iter().flatten().enumerate() {
            let id: u64 = id_of(r).unwrap();
            assert!(ids.insert(id));
            assert_eq!((r.get("IsChainLocked"), r.get("IsBossRoom")), (Some(&Node::Bool(true)), Some(&Node::Bool(true))));
            let key: u32 = crate::murmur::murmur3_32(id.to_string().as_bytes(), 0);
            let mine: Vec<&Node> = members.iter().filter(|m| m.get("Hash") == Some(&Node::U32(key))).collect();
            assert_eq!(mine.len(), 1, "{id}");
            assert_eq!(mine[0].get("Value"), Some(&Node::U32(hash_name(&door_flag(i)))));
            assert!(bools.contains(&u64::from(hash_name(&door_flag(i)))));
        }
        assert_eq!(ids.len(), 60);
        let shape = |r: &Node| -> Vec<(String, std::mem::Discriminant<Node>)> {
            match r {
                Node::Map(m) => m.iter().map(|(k, v)| (k.clone(), std::mem::discriminant(v))).collect(),
                _ => Vec::new(),
            }
        };
        let locked: Node = old.root.get("FireTemple").map(|m| doors(m).find(|r| r.get("IsBossRoom") == Some(&Node::Bool(true))).unwrap().clone()).unwrap();
        assert!(added.iter().flatten().all(|r| shape(r) == shape(&locked)));
        assert!(members.iter().all(|m| shape(m) == shape(&members[0])));

        let exps: &[Node] = list(&data, "BoolExp");
        let hearts: &[Node] = map.root.get(VILLAGE).and_then(|m| m.get("CollectHeart")).and_then(Node::as_arr).unwrap();
        assert_eq!(hearts.len(), 12);
        for (i, r) in hearts.iter().enumerate() {
            let name: String = strings(r, "GameDataHashName");
            assert_eq!(name, show_flag(i));
            assert_eq!((r.get("Type"), r.get("IsInvisible")), (Some(&Node::I32(2)), Some(&Node::Bool(false))));
            let k: u64 = u64::from(hash_name(&name));
            let hit: Vec<&Node> = exps.iter().filter(|e| row_hash(e) == Some(k)).collect();
            assert_eq!(hit.len(), 1, "{name}");
            let (c, d): (u64, u64) = (u64::from(hash_name(COMPASS)), u64::from(hash_name(&done_flag(i))));
            assert!(bools.contains(&c) && bools.contains(&d) && !bools.contains(&k));
            let terms: Vec<Node> = vec![tok(OP_BOOL, Some(c)), tok(OP_BOOL, Some(d)), tok(OP_NOT, None), tok(OP_AND, None)];
            assert_eq!(hit[0].get("Values"), Some(&Node::Arr(terms)));
        }

        let ts: Vec<Tex> = bntx::parse(&raws[2]).unwrap();
        let src: Vec<u8> = rf.read_zs(ICONS).unwrap();
        assert_eq!(bntx::parse(&src).unwrap(), ts);
        let mut same: Vec<u8> = raws[2].clone();
        for (from, to) in SWAPS {
            let (a, b): (&Tex, &Tex) = (tex(&ts, from).unwrap(), tex(&ts, to).unwrap());
            assert_eq!(raws[2][b.off..b.off + b.size], src[a.off..a.off + a.size], "{to}");
            assert_ne!(src[b.off..b.off + b.size], src[a.off..a.off + a.size], "{to}");
            same[b.off..b.off + b.size].copy_from_slice(&src[b.off..b.off + b.size]);
        }
        assert!(same == src);
        for (_, to) in SWAPS.iter().filter(|(a, _)| !a.contains("Sh_")) {
            assert_eq!(bntx::decode(&raws[2], tex(&ts, to).unwrap()).unwrap().1, 0);
        }
    }
}
