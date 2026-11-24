use std::f32::consts::{FRAC_PI_2, PI};

use crate::byml::{Byml, Node};
use crate::difficulty::ambush::{actor, euler, floats, fresh, text, vec3, wrap};
use crate::error::{Error as E, Res};
use crate::flow_locations::dict_id;
use crate::json::{self, Json};
use crate::placement::{banc_files, hash_of};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const SETTING: &str = "moved_gold_skulltulas";
pub const NUM: u16 = 156;
pub const DATA: &str = include_str!("../../../../data/gs_positions.json");
pub const SKULL: &str = "Enemy_Skulltula_Gold";
pub const DECOY: &str = "Enemy_Skullwalltula";
pub const NOCTURNAL: &str = "Enemy_Skulltula_Gold_Nocturnal";
pub const SEED: &str = "ootrr moved gold skulltulas";
pub const WALL_PITCH: f32 = FRAC_PI_2;
pub const ACTORS: &str = "Actors";
pub const GROUPS: [&str; 2] = ["FarDeleteGroups", "SimultaneousGroups"];
pub const NOTE: &str = "Gold Skulltulas that have a new spot in the shipped list sit there instead of at their usual place, and a plain wall Skulltula waits at the old spot (not where a Gold Skulltula only comes out at night, and not in peaceful places such as the Kokiri village). Some old spots also have a boulder or another obstacle in front of them. The tokens, the item drops and the logic are unchanged: each new spot needs nothing the old one did not need.";

pub const OBSTACLES: [(&str, &str); 4] = [("boulder", "Obj_BrokenRock_A_01"), ("boulder_small", "Obj_BrokenRock_A_02"), ("rock", "Obj_LiftRock_A_01"), ("silver", "Obj_LiftRock_B_01")];
pub const LITERAL: [&str; 2] = ["Obj_", "Land_"];

#[derive(Clone, Debug, PartialEq)]
pub struct Obstacle {
    pub kind: String,
    pub at: [f32; 3],
    pub facing: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub hash: u64,
    pub name: String,
    pub file: String,
    pub at: [f32; 3],
    pub facing: Option<f32>,
    pub rot: Option<[f32; 3]>,
    pub obstacles: Vec<Obstacle>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub entries: Vec<Entry>,
    pub skipped: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub file: String,
    pub hash: u64,
    pub at: [f32; 3],
    pub rot: [f32; 3],
    pub scale: Option<[f32; 3]>,
    pub dynamic: Vec<(String, Json)>,
    pub groups: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub file: String,
    pub gyaml: String,
    pub hash: u64,
    pub at: [f32; 3],
    pub rot: [f32; 3],
    pub scale: Option<[f32; 3]>,
    pub dynamic: String,
}

pub fn actor_for(kind: &str) -> Option<&str> {
    match OBSTACLES.iter().find(|(k, _)| *k == kind) {
        Some((_, a)) => Some(a),
        None if LITERAL.iter().any(|p| kind.starts_with(p)) && kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => Some(kind),
        None => None,
    }
}

pub fn active() -> bool {
    table().is_ok_and(|t| !t.entries.is_empty())
}

pub fn pack_of(actor: &str) -> String {
    format!("Pack/Actor/{actor}.pack.zs")
}

fn num(j: &Json) -> Res<f32> {
    j.as_f64().map(|v| v as f32).ok_or(E::Format("gold skulltula positions: a number is expected"))
}

fn triple(j: Option<&Json>, what: &'static str) -> Res<[f32; 3]> {
    match j.and_then(|v| v.as_arr()) {
        Some([x, y, z]) => Ok([num(x)?, num(y)?, num(z)?]),
        _ => Err(E::Format(what)),
    }
}

fn finite(v: [f32; 3]) -> bool {
    v.iter().all(|x| x.is_finite())
}

fn entry(v: &Json) -> Res<Entry> {
    let hash: u64 = v.get("hash").and_then(|x| x.as_str()).and_then(|s| s.parse::<u64>().ok()).ok_or(E::Format("gold skulltula positions: an entry has no numeric hash text"))?;
    let name: String = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let file: String = v.get("file").and_then(|x| x.as_str()).ok_or(E::Format("gold skulltula positions: an entry has no map file"))?.to_string();
    if !file.starts_with("Banc/") || !file.ends_with(".bcett.byml.zs") {
        return Err(E::Msg(format!("gold skulltula positions: {file} is not a map file")));
    }
    let at: [f32; 3] = triple(v.get("to"), "gold skulltula positions: an entry has no new position")?;
    let facing: Option<f32> = match v.get("facing") {
        Some(f) => Some(num(f)?.to_radians()),
        None => None,
    };
    let rot: Option<[f32; 3]> = match v.get("rotate") {
        Some(r) => Some(triple(Some(r), "gold skulltula positions: rotate needs three numbers")?),
        None => None,
    };
    let mut obstacles: Vec<Obstacle> = Vec::new();
    for o in v.get("obstacles").and_then(|x| x.as_arr()).unwrap_or(&[]) {
        let kind: String = o.get("kind").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if actor_for(&kind).is_none() {
            return Err(E::Msg(format!("gold skulltula positions: {name} has an obstacle of unknown kind {kind}")));
        }
        let turn: f32 = match o.get("facing") {
            Some(f) => num(f)?.to_radians(),
            None => 0.0,
        };
        obstacles.push(Obstacle { kind, at: triple(o.get("at"), "gold skulltula positions: an obstacle has no position")?, facing: turn });
    }
    if !finite(at) || obstacles.iter().any(|o| !finite(o.at)) || rot.is_some_and(|r| !finite(r)) {
        return Err(E::Msg(format!("gold skulltula positions: {name} has a position that is not a number")));
    }
    Ok(Entry { hash, name, file, at, facing, rot, obstacles })
}

pub fn parse(t: &str) -> Res<Table> {
    let j: Json = json::parse(t)?;
    if j.get("format").and_then(|v| v.as_i64()) != Some(1) {
        return Err(E::Format("gold skulltula positions: unsupported format"));
    }
    let mut out: Table = Table::default();
    for v in j.get("entries").and_then(|v| v.as_arr()).ok_or(E::Format("gold skulltula positions: no entries list"))? {
        let e: Entry = entry(v)?;
        if out.entries.iter().any(|x| x.hash == e.hash && x.file == e.file) {
            return Err(E::Msg(format!("gold skulltula positions: {} is listed twice for {}", e.name, e.file)));
        }
        out.entries.push(e);
    }
    for v in j.get("skipped").and_then(|v| v.as_arr()).unwrap_or(&[]) {
        out.skipped.push(v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string());
    }
    Ok(out)
}

pub fn table() -> Res<Table> {
    parse(DATA)
}

pub fn wall_rot(facing: f32) -> [f32; 3] {
    euler(WALL_PITCH, wrap(facing + PI))
}

fn locate(y: &Byml, hash: u64) -> Option<usize> {
    y.root.get(ACTORS)?.as_arr()?.iter().position(|a| hash_of(a) == Some(hash) && text(a, "Gyaml") == SKULL)
}

pub fn nocturnal(a: &Node) -> bool {
    a.get("Dynamic").and_then(|d| d.get(NOCTURNAL)) == Some(&Node::Bool(true))
}

pub fn decoy_here(file: &str, a: &Node) -> bool {
    let calm: bool = crate::difficulty::horde::map_of(file).map_or(true, |m| !crate::difficulty::horde::wanted(&m));
    !calm && !nocturnal(a)
}

pub fn apply(y: &mut Byml, e: &Entry, raw: &[u8]) -> Res<usize> {
    let Some(i) = locate(y, e.hash) else {
        return Ok(0);
    };
    let acts: &mut Vec<Node> = y.root.get_mut(ACTORS).and_then(|a| a.as_arr_mut()).ok_or(E::Format("gold skulltula positions: the map has no actor list"))?;
    let was: [f32; 3] = vec3(&acts[i], "Translate").ok_or(E::Format("gold skulltula positions: the skulltula has no position"))?;
    let was_rot: [f32; 3] = vec3(&acts[i], "Rotate").unwrap_or([0.0; 3]);
    let new_rot: [f32; 3] = match (e.rot, e.facing) {
        (Some(r), _) => r,
        (None, Some(f)) => wall_rot(f),
        (None, None) => was_rot,
    };
    let decoy: bool = decoy_here(&e.file, &acts[i]);
    acts[i].set("Translate", floats(e.at));
    acts[i].set("Rotate", floats(new_rot));
    let held: [&[u8]; 1] = [raw];
    let mut n: usize = 1;
    let mut added: Vec<(&str, [f32; 3], [f32; 3])> = if decoy { vec![(DECOY, was, was_rot)] } else { Vec::new() };
    for o in &e.obstacles {
        let name: &str = actor_for(&o.kind).ok_or_else(|| E::Msg(format!("gold skulltula positions: unknown obstacle kind {}", o.kind)))?;
        added.push((name, o.at, euler(0.0, wrap(o.facing))));
    }
    for (k, (name, at, rot)) in added.into_iter().enumerate() {
        let mut h: u64 = fresh(&held, &format!("{SEED} {} {} {k}", e.hash, e.file));
        while acts.iter().any(|a| hash_of(a) == Some(h)) {
            h = h.wrapping_add(1);
        }
        acts.push(actor(name, h, at, rot));
        n += 1;
    }
    Ok(n)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    stage_with(rf, have, &table()?)
}

pub fn stage_with(rf: &mut Romfs, have: Have, t: &Table) -> Res<Vec<Out>> {
    let mut files: Vec<&str> = t.entries.iter().map(|e| e.file.as_str()).collect();
    files.sort();
    files.dedup();
    let mut outs: Vec<Out> = Vec::new();
    for e in &t.entries {
        for o in &e.obstacles {
            let name: &str = actor_for(&o.kind).ok_or_else(|| E::Msg(format!("gold skulltula positions: unknown obstacle kind {}", o.kind)))?;
            if have(&pack_of(name)).is_none() && rf.read(&pack_of(name)).is_err() {
                return Err(E::Msg(format!("gold skulltula positions: the game has no actor {name} for the obstacle of {}", e.name)));
            }
        }
    }
    for f in files {
        let z: Vec<u8> = match have(f) {
            Some(b) => b,
            None => rf.read(f)?,
        };
        let dict: u32 = dict_id(&z).unwrap_or(BANC_DICT);
        let raw: Vec<u8> = rf.zs.decompress(&z)?;
        let mut y: Byml = Byml::parse(&raw)?;
        for e in t.entries.iter().filter(|e| e.file == f) {
            if apply(&mut y, e, &raw)? == 0 {
                return Err(E::Msg(format!("gold skulltula positions: {} is not a Gold Skulltula in {f}, the game files differ", e.name)));
            }
        }
        let bytes: Vec<u8> = y.write()?;
        outs.push(Out { path: f.to_string(), old: raw.len(), new: bytes.len(), z: zs::compress_raw(&bytes, Some(dict))? });
    }
    Ok(outs)
}

fn json_of(n: &Node) -> Json {
    match n {
        Node::Null => Json::Null,
        Node::Bool(b) => Json::Bool(*b),
        Node::I32(v) => Json::Int(i64::from(*v)),
        Node::U32(v) => Json::Int(i64::from(*v)),
        Node::I64(v) => Json::Int(*v),
        Node::U64(v) => Json::Str(v.to_string()),
        Node::F32(v) => Json::Num(f64::from(*v)),
        Node::F64(v) => Json::Num(*v),
        Node::Str(s) => Json::Str(s.clone()),
        Node::Bin(b) => Json::Str(format!("{} bytes", b.len())),
        Node::Arr(v) => Json::Arr(v.iter().map(json_of).collect()),
        Node::Map(m) => Json::Obj(m.iter().map(|(k, v)| (k.clone(), json_of(v))).collect()),
    }
}

fn group_names(y: &Byml, hash: u64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for g in y.root.get("AiGroups").and_then(|a| a.as_arr()).unwrap_or(&[]) {
        let hit: bool = g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]).iter().any(|r| matches!(r.get("Reference"), Some(Node::U64(h)) if *h == hash));
        if hit {
            out.push(format!("AiGroup {}", text(g, "Logic")));
        }
    }
    for k in GROUPS {
        for g in y.root.get(k).and_then(|a| a.as_arr()).unwrap_or(&[]) {
            if g.as_arr().unwrap_or(&[]).iter().any(|h| matches!(h, Node::U64(x) if *x == hash)) {
                out.push(k.to_string());
            }
        }
    }
    out
}

fn dynamic_of(a: &Node) -> Vec<(String, Json)> {
    match a.get("Dynamic") {
        Some(Node::Map(m)) => m.iter().map(|(k, v)| (k.clone(), json_of(v))).collect(),
        _ => Vec::new(),
    }
}

pub fn scan(rf: &mut Romfs) -> Res<Vec<Found>> {
    let mut out: Vec<Found> = Vec::new();
    for f in banc_files(rf)? {
        let y: Byml = rf.read_byml(&f)?;
        for a in y.root.get(ACTORS).and_then(|a| a.as_arr()).unwrap_or(&[]) {
            let Some(hash) = hash_of(a).filter(|_| text(a, "Gyaml") == SKULL) else {
                continue;
            };
            out.push(Found { file: f.clone(), hash, at: vec3(a, "Translate").unwrap_or([0.0; 3]), rot: vec3(a, "Rotate").unwrap_or([0.0; 3]), scale: vec3(a, "Scale"), dynamic: dynamic_of(a), groups: group_names(&y, hash) });
        }
    }
    Ok(out)
}

pub fn census(rf: &mut Romfs, part: &str) -> Res<Vec<Seen>> {
    let mut out: Vec<Seen> = Vec::new();
    for f in banc_files(rf)? {
        let y: Byml = rf.read_byml(&f)?;
        for a in y.root.get(ACTORS).and_then(|a| a.as_arr()).unwrap_or(&[]) {
            let g: &str = text(a, "Gyaml");
            if !g.contains(part) {
                continue;
            }
            let dynamic: String = Json::Obj(dynamic_of(a)).pretty().replace('\n', " ");
            out.push(Seen { file: f.clone(), gyaml: g.to_string(), hash: hash_of(a).unwrap_or(0), at: vec3(a, "Translate").unwrap_or([0.0; 3]), rot: vec3(a, "Rotate").unwrap_or([0.0; 3]), scale: vec3(a, "Scale"), dynamic });
        }
    }
    Ok(out)
}

pub fn found_json(f: &Found) -> Json {
    let v3 = |v: [f32; 3]| Json::Arr(v.iter().map(|x| Json::Num(f64::from(*x))).collect());
    let mut j: Json = Json::obj().with("file", Json::Str(f.file.clone())).with("hash", Json::Str(f.hash.to_string())).with("at", v3(f.at)).with("rot", v3(f.rot));
    if let Some(s) = f.scale {
        j.put("scale", v3(s));
    }
    j.put("dynamic", Json::Obj(f.dynamic.clone()));
    j.put("groups", Json::strs(f.groups.iter().map(|s| s.as_str())));
    j
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Option<Romfs> {
        let p: std::path::PathBuf = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from)?;
        Romfs::open(&p).ok()
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn sample(hash: u64, at: [f32; 3]) -> Entry {
        Entry { hash, name: "Test GS".to_string(), file: "Banc/Test/Test_Static.bcett.byml.zs".to_string(), at, facing: Some(0.0), rot: None, obstacles: Vec::new() }
    }

    fn map() -> Byml {
        let mut gs: Node = actor(SKULL, 77, [1.0, 2.0, 3.0], [FRAC_PI_2, 0.0, 0.0]);
        gs.set("Dynamic", Node::Map(vec![("Drop__DropActor".to_string(), Node::Str("Obj_Heart".to_string()))]));
        let other: Node = actor("Enemy_Keese", 88, [9.0, 9.0, 9.0], [0.0; 3]);
        let mut root: Node = Node::Map(Vec::new());
        root.set(ACTORS, Node::Arr(vec![gs, other]));
        Byml { root, version: 7, big: false }
    }

    fn acts(y: &Byml) -> &[Node] {
        y.root.get(ACTORS).unwrap().as_arr().unwrap()
    }

    const ONE: &str = r#"{"format":1,"entries":[{"hash":"5","name":"A","file":"Banc/A/A_Static.bcett.byml.zs","to":[1,2,3]}]}"#;

    #[test]
    fn the_shipped_list_parses_and_the_setting_is_off_by_default() {
        let t: Table = table().unwrap();
        for e in &t.entries {
            assert!(e.file.starts_with("Banc/"), "{}", e.name);
        }
        assert!(!crate::difficulty::Opts::default().gs_move);
        let mut bad: Vec<String> = Vec::new();
        let o: crate::difficulty::Opts = crate::difficulty::read(&crate::settings::Settings::default(), &mut bad);
        assert!(bad.is_empty() && !o.gs_move && !o.any());
    }

    #[test]
    fn bad_lists_are_refused() {
        assert!(parse(r#"{"format":2,"entries":[]}"#).is_err());
        assert!(parse(r#"{"format":1}"#).is_err());
        let t: Table = parse(ONE).unwrap();
        assert_eq!(t.entries.len(), 1);
        assert_eq!(t.entries[0].at, [1.0, 2.0, 3.0]);
        assert!(parse(&ONE.replace(r#""5""#, r#""five""#)).is_err());
        assert!(parse(&ONE.replace("Banc/A/A_Static.bcett.byml.zs", "Pack/x")).is_err());
        assert!(parse(&ONE.replace("[1,2,3]", "[1,2]")).is_err());
        let two: String = ONE.replace("]}]}", r#"]},{"hash":"5","name":"B","file":"Banc/A/A_Static.bcett.byml.zs","to":[1,2,3]}]}"#);
        assert!(parse(&two).is_err());
        assert!(parse(&ONE.replace(r#""to""#, r#""obstacles":[{"kind":"lava","at":[0,0,0]}],"to""#)).is_err());
        assert!(parse(&ONE.replace(r#""to""#, r#""obstacles":[{"kind":"boulder","at":[0,0,0]}],"to""#)).is_ok());
        assert!(parse(&ONE.replace(r#""to""#, r#""obstacles":[{"kind":"Obj_LiftRock_C_01","at":[0,0,0]}],"to""#)).is_ok());
    }

    #[test]
    fn the_converter_output_parses() {
        let t: Table = parse(r#"{"format":1,"entries":[{"hash":"17067594426901953848","name":"KF GS Know It All House","file":"Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs","to":[-77.99,116.854,-17.619],"facing":90.0,"obstacles":[{"kind":"boulder","at":[-84.79,115.854,-16.119],"facing":0.0}],"step":1}],"skipped":[{"name":"KF GS Bean Patch","hash":"9623998892552467148","step":2}]}"#).unwrap();
        assert_eq!(t.entries.len(), 1);
        assert_eq!(t.entries[0].hash, 17067594426901953848);
        assert_eq!(t.entries[0].obstacles.len(), 1);
        assert_eq!(t.skipped, vec!["KF GS Bean Patch".to_string()]);
    }

    #[test]
    fn an_entry_moves_the_actor_and_leaves_a_wall_skulltula_behind() {
        let mut y: Byml = map();
        let n: usize = apply(&mut y, &sample(77, [10.0, 20.0, 30.0]), b"raw").unwrap();
        assert_eq!(n, 2);
        let a: &[Node] = acts(&y);
        assert_eq!(a.len(), 3);
        assert_eq!(vec3(&a[0], "Translate"), Some([10.0, 20.0, 30.0]));
        assert_eq!(text(&a[0], "Gyaml"), SKULL);
        assert_eq!(hash_of(&a[0]), Some(77));
        assert_eq!(a[0].get("Dynamic").and_then(|d| d.get("Drop__DropActor")), Some(&Node::Str("Obj_Heart".to_string())));
        assert_eq!(text(&a[2], "Gyaml"), DECOY);
        assert_eq!(vec3(&a[2], "Translate"), Some([1.0, 2.0, 3.0]));
        assert_eq!(vec3(&a[2], "Rotate"), Some([FRAC_PI_2, 0.0, 0.0]));
        assert!(hash_of(&a[2]).is_some_and(|h| h != 77 && h != 88));
        assert_eq!(vec3(&a[1], "Translate"), Some([9.0, 9.0, 9.0]));
    }

    #[test]
    fn no_decoy_for_a_night_only_skulltula_or_in_a_peaceful_place() {
        let mut y: Byml = map();
        let gs: &mut Node = &mut y.root.get_mut(ACTORS).unwrap().as_arr_mut().unwrap()[0];
        gs.set("Dynamic", Node::Map(vec![(NOCTURNAL.to_string(), Node::Bool(true))]));
        assert_eq!(apply(&mut y, &sample(77, [10.0, 20.0, 30.0]), b"raw").unwrap(), 1);
        assert_eq!(acts(&y).iter().filter(|a| text(a, "Gyaml") == DECOY).count(), 0);
        for f in ["Banc/KokiriForest/KokiriForest_Child_Static.bcett.byml.zs", "Banc/KakarikoVillage/KakarikoVillage_Child_Static.bcett.byml.zs"] {
            let mut y: Byml = map();
            let e: Entry = Entry { file: f.to_string(), ..sample(77, [10.0, 20.0, 30.0]) };
            assert_eq!(apply(&mut y, &e, b"raw").unwrap(), 1, "{f}");
            assert_eq!(acts(&y).iter().filter(|a| text(a, "Gyaml") == DECOY).count(), 0, "{f}");
        }
        let mut y: Byml = map();
        let e: Entry = Entry { file: "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs".to_string(), ..sample(77, [10.0, 20.0, 30.0]) };
        assert_eq!(apply(&mut y, &e, b"raw").unwrap(), 2);
    }

    #[test]
    fn the_facing_or_an_explicit_rotation_sets_the_turn() {
        let r: [f32; 3] = wall_rot(0.0);
        assert!(r.iter().all(|x| x.is_finite()));
        let mut e: Entry = sample(77, [0.0; 3]);
        e.facing = None;
        let mut y: Byml = map();
        apply(&mut y, &e, b"raw").unwrap();
        assert_eq!(vec3(&acts(&y)[0], "Rotate"), Some([FRAC_PI_2, 0.0, 0.0]));
        e.rot = Some([0.0, 1.0, 0.0]);
        let mut y: Byml = map();
        apply(&mut y, &e, b"raw").unwrap();
        assert_eq!(vec3(&acts(&y)[0], "Rotate"), Some([0.0, 1.0, 0.0]));
        e.rot = None;
        e.facing = Some(0.0);
        let mut y: Byml = map();
        apply(&mut y, &e, b"raw").unwrap();
        assert_eq!(vec3(&acts(&y)[0], "Rotate"), Some(r));
    }

    #[test]
    fn obstacles_are_added_with_their_own_hashes() {
        let mut y: Byml = map();
        let mut e: Entry = sample(77, [10.0, 20.0, 30.0]);
        e.obstacles = vec![Obstacle { kind: "boulder".to_string(), at: [1.0, 2.0, 4.0], facing: 0.5 }, Obstacle { kind: "silver".to_string(), at: [1.0, 2.0, 5.0], facing: 0.0 }];
        assert_eq!(apply(&mut y, &e, b"raw").unwrap(), 4);
        let a: &[Node] = acts(&y);
        assert_eq!(text(&a[3], "Gyaml"), "Obj_BrokenRock_A_01");
        assert_eq!(text(&a[4], "Gyaml"), "Obj_LiftRock_B_01");
        let mut hs: Vec<u64> = a.iter().filter_map(hash_of).collect();
        hs.sort();
        hs.dedup();
        assert_eq!(hs.len(), 5);
    }

    #[test]
    fn an_actor_that_is_not_a_gold_skulltula_is_not_touched() {
        let mut y: Byml = map();
        assert_eq!(apply(&mut y, &sample(88, [0.0; 3]), b"raw").unwrap(), 0);
        assert_eq!(apply(&mut y, &sample(1234, [0.0; 3]), b"raw").unwrap(), 0);
        assert_eq!(y, map());
    }

    #[test]
    fn no_entries_stage_nothing_and_the_default_build_is_unchanged() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        assert!(stage_with(&mut rf, &none, &Table::default()).unwrap().is_empty());
        let outs: Vec<Out> = crate::difficulty::stage(&mut rf, &crate::difficulty::Opts::default(), &none, "seed").unwrap();
        assert!(outs.is_empty());
        let on: Vec<Out> = crate::difficulty::stage(&mut rf, &crate::difficulty::Opts { gs_move: true, ..crate::difficulty::Opts::default() }, &none, "seed").unwrap();
        assert_eq!(on.len() == 0, table().unwrap().entries.is_empty());
    }

    #[test]
    fn a_real_gold_skulltula_moves_in_the_game_map() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let found: Vec<Found> = scan(&mut rf).unwrap();
        assert_eq!(found.iter().map(|f| f.hash).collect::<std::collections::BTreeSet<u64>>().len(), 100);
        let kf: &Found = found.iter().find(|f| f.file.contains("KokiriForest_Child_Static")).unwrap();
        let t: Table = Table { entries: vec![Entry { hash: kf.hash, name: "KF test".to_string(), file: kf.file.clone(), at: [kf.at[0] + 2.0, kf.at[1], kf.at[2]], facing: Some(1.0), rot: None, obstacles: vec![Obstacle { kind: "boulder".to_string(), at: kf.at, facing: 0.0 }] }], skipped: Vec::new() };
        let outs: Vec<Out> = stage_with(&mut rf, &none, &t).unwrap();
        let y: Byml = Byml::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        let was: Byml = rf.read_byml(&kf.file).unwrap();
        assert_eq!(acts(&y).len(), acts(&was).len() + 1, "Kokiri Forest is peaceful: only the boulder is added, no wall Skulltula");
        let f: &Found = found.iter().find(|f| f.file.contains("DodongoCavern_Static")).unwrap();
        let to: [f32; 3] = [f.at[0] + 2.0, f.at[1], f.at[2]];
        let t: Table = Table { entries: vec![Entry { hash: f.hash, name: "DC test".to_string(), file: f.file.clone(), at: to, facing: Some(1.0), rot: None, obstacles: vec![Obstacle { kind: "boulder".to_string(), at: f.at, facing: 0.0 }] }], skipped: Vec::new() };
        let outs: Vec<Out> = stage_with(&mut rf, &none, &t).unwrap();
        assert_eq!(outs.len(), 1);
        let y: Byml = Byml::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        let was: Byml = rf.read_byml(&f.file).unwrap();
        assert_eq!(acts(&y).len(), acts(&was).len() + 2);
        let moved: &Node = acts(&y).iter().find(|a| hash_of(a) == Some(f.hash)).unwrap();
        assert_eq!(text(moved, "Gyaml"), SKULL);
        assert_eq!(vec3(moved, "Translate"), Some(to));
        let decoys: Vec<&Node> = acts(&y).iter().filter(|a| text(a, "Gyaml") == DECOY && vec3(a, "Translate") == Some(f.at)).collect();
        assert_eq!(decoys.len(), 1);
    }

    #[test]
    fn every_shipped_move_keeps_its_skulltula_its_token_and_its_map() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let t: Table = table().unwrap();
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let mut tokens: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new();
        for l in d.cat.locs.iter().filter(|l| l.kind == crate::slice::skulls::KIND) {
            tokens.extend(crate::slice::skull_names::hashes(&d, &l.name));
        }
        let outs: Vec<Out> = stage(&mut rf, &none).unwrap();
        let mut files: Vec<&str> = t.entries.iter().map(|e| e.file.as_str()).collect();
        files.sort();
        files.dedup();
        assert_eq!(outs.len(), files.len());
        for f in files {
            let o: &Out = outs.iter().find(|o| o.path == f).unwrap_or_else(|| panic!("{f} is not staged"));
            let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let was: Byml = rf.read_byml(f).unwrap();
            let here: Vec<&Entry> = t.entries.iter().filter(|e| e.file == f).collect();
            let added: usize = here.iter().map(|e| usize::from(decoy_here(&e.file, acts(&was).iter().find(|a| hash_of(a) == Some(e.hash)).unwrap())) + e.obstacles.len()).sum();
            assert_eq!(acts(&y).len(), acts(&was).len() + added, "{f}: only the wall Skulltulas and obstacles are added");
            for e in here {
                assert!(tokens.contains(&e.hash), "{}: the randomizer counts this Gold Skulltula's token", e.name);
                let old: &Node = acts(&was).iter().find(|a| hash_of(a) == Some(e.hash)).unwrap();
                let now: Vec<&Node> = acts(&y).iter().filter(|a| hash_of(a) == Some(e.hash)).collect();
                assert_eq!(now.len(), 1, "{}: the Gold Skulltula is still there, once", e.name);
                assert_eq!(text(now[0], "Gyaml"), SKULL);
                assert_eq!(vec3(now[0], "Translate"), Some(e.at), "{}: at its new spot", e.name);
                assert_eq!(now[0].get("Dynamic"), old.get("Dynamic"), "{}: its drop and flags are unchanged", e.name);
                let from: [f32; 3] = vec3(old, "Translate").unwrap();
                assert_eq!(acts(&y).iter().filter(|a| text(a, "Gyaml") == SKULL && vec3(a, "Translate") == Some(from)).count(), 0, "{}: nothing golden is left at the old spot", e.name);
                let want: usize = usize::from(decoy_here(&e.file, old));
                assert_eq!(acts(&y).iter().filter(|a| text(a, "Gyaml") == DECOY && vec3(a, "Translate") == Some(from)).count(), want, "{}: a wall Skulltula waits at the old spot only by day-and-night spots outside peaceful places", e.name);
                if nocturnal(old) || e.file.contains("KokiriForest_Child") {
                    assert_eq!(want, 0, "{}: no decoy", e.name);
                }
            }
            assert!(Byml::parse(&y.write().unwrap()).is_ok(), "{f} parses after writing");
        }
    }

    #[test]
    fn a_missing_obstacle_actor_is_refused() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let found: Vec<Found> = scan(&mut rf).unwrap();
        let f: &Found = &found[0];
        let t: Table = Table { entries: vec![Entry { hash: f.hash, name: "x".to_string(), file: f.file.clone(), at: f.at, facing: None, rot: None, obstacles: vec![Obstacle { kind: "Obj_NoSuchRock_Z_99".to_string(), at: f.at, facing: 0.0 }] }], skipped: Vec::new() };
        assert!(stage_with(&mut rf, &none, &t).is_err());
    }
}
