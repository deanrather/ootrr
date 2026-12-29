use std::collections::BTreeSet as BS;

use crate::ap::saved::MAX_NAME;
use crate::difficulty::saved_flags;
use crate::error::{Error as E, Res};
use crate::json::{self as js, Json as J};
use crate::settings::Settings;

pub const ROOMS: &str = include_str!("../../../data/silver_rupee_rooms.json");
pub const ROOMS_FILE: &str = "data/silver_rupee_rooms.json";
pub const SPOTS: usize = 5;
pub const MIN_SECONDS: f32 = 10.0;
pub const MAX_SECONDS: f32 = 300.0;
pub const SWITCH_AHEAD: f32 = 2.5;
pub const FLAG_KIND: &str = "Gems";
pub const GOT: usize = 4;
pub const LOCKS: [&str; 2] = ["LockMinusZ", "LockPlusZ"];
pub const UNTIMED_SETTING: Option<&str> = None;
const KEYS: [&str; 14] = ["id", "map", "room", "label", "target", "spots", "timed", "seconds", "switch", "counter", "needs_unshuffled_entrances", "shuffle", "enabled", "notes"];
const OPTIONAL: [&str; 2] = ["counter", "needs_unshuffled_entrances"];
const GATE_KEYS: [&str; 4] = ["kind", "gate_id", "shutter_hash", "lock"];
const CHEST_KEYS: [&str; 2] = ["kind", "chest_hash"];

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Gate { gate_id: String, shutter_hash: Option<u64>, lock: Option<String> },
    Chest { chest_hash: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchSpot {
    pub pos: [f32; 3],
    pub yaw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CounterSpot {
    pub pos: [f32; 3],
    pub scale: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SilverRoom {
    pub key: String,
    pub id: u64,
    pub map: String,
    pub room: Option<i32>,
    pub label: String,
    pub target: Target,
    pub spots: [[f32; 3]; SPOTS],
    pub timed: bool,
    pub seconds: f32,
    pub switch: Option<SwitchSpot>,
    pub counter: Option<CounterSpot>,
    pub needs_unshuffled_entrances: bool,
    pub shuffle: bool,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Shuffled,
    Timed,
    Untimed,
    Off,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveRoom {
    pub room: SilverRoom,
    pub mode: Mode,
}

struct Exact<'a> {
    nodes: Vec<&'a J>,
    toks: Vec<&'a str>,
}

fn bad(key: &str, why: &str) -> E {
    E::Msg(format!("{ROOMS_FILE} {key}: {why}"))
}

fn tokens(text: &str) -> Vec<&str> {
    let b: &[u8] = text.as_bytes();
    let mut out: Vec<&str> = Vec::new();
    let mut i: usize = 0;
    let mut quoted: bool = false;
    while i < b.len() {
        let c: u8 = b[i];
        if quoted {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                quoted = false;
            }
            i += 1;
            continue;
        }
        if c == b'"' {
            quoted = true;
            i += 1;
            continue;
        }
        if c == b'-' || c.is_ascii_digit() {
            let s: usize = i;
            while i < b.len() && (b[i].is_ascii_digit() || b".eE+-".contains(&b[i])) {
                i += 1;
            }
            out.push(text.get(s..i).unwrap_or(""));
            continue;
        }
        i += 1;
    }
    out
}

fn numbers<'a>(j: &'a J, out: &mut Vec<&'a J>) {
    match j {
        J::Int(_) | J::Num(_) => out.push(j),
        J::Arr(a) => a.iter().for_each(|x| numbers(x, out)),
        J::Obj(m) => m.iter().for_each(|(_, x)| numbers(x, out)),
        _ => {}
    }
}

impl<'a> Exact<'a> {
    fn new(text: &'a str, root: &'a J) -> Res<Exact<'a>> {
        let mut nodes: Vec<&'a J> = Vec::new();
        numbers(root, &mut nodes);
        let toks: Vec<&'a str> = tokens(text);
        if nodes.len() != toks.len() {
            return Err(E::Msg(format!("{ROOMS_FILE}: {} numbers parsed but {} found in the text", nodes.len(), toks.len())));
        }
        Ok(Exact { nodes, toks })
    }

    fn u64(&self, v: &J) -> Option<u64> {
        let i: usize = self.nodes.iter().position(|n| std::ptr::eq(*n, v))?;
        self.toks.get(i)?.parse::<u64>().ok()
    }
}

fn field<'a>(o: &'a J, key: &str, name: &str) -> Res<&'a J> {
    o.get(name).ok_or_else(|| bad(key, &format!("field {name} is missing")))
}

fn only(o: &J, key: &str, what: &str, keys: &[&str]) -> Res<()> {
    let m: &[(String, J)] = o.as_obj().ok_or_else(|| bad(key, &format!("{what} is not an object")))?;
    for (k, _) in m {
        if !keys.contains(&k.as_str()) {
            return Err(bad(key, &format!("{what} has the unknown field {k}")));
        }
    }
    Ok(())
}

fn flag_of(o: &J, key: &str, name: &str) -> Res<bool> {
    field(o, key, name)?.as_bool().ok_or_else(|| bad(key, &format!("field {name} is not true or false")))
}

fn f32_of(v: &J, key: &str, what: &str) -> Res<f32> {
    let f: f64 = v.as_f64().ok_or_else(|| bad(key, &format!("{what} is not a number")))?;
    let x: f32 = f as f32;
    if !x.is_finite() {
        return Err(bad(key, &format!("{what} is not a finite number")));
    }
    Ok(x)
}

fn vec3(v: &J, key: &str, what: &str) -> Res<[f32; 3]> {
    let a: &[J] = v.as_arr().ok_or_else(|| bad(key, &format!("{what} is not a list")))?;
    if a.len() != 3 {
        return Err(bad(key, &format!("{what} has {} numbers, not 3", a.len())));
    }
    Ok([f32_of(&a[0], key, what)?, f32_of(&a[1], key, what)?, f32_of(&a[2], key, what)?])
}

fn hash(x: &Exact, o: &J, key: &str, name: &str) -> Res<u64> {
    let v: &J = field(o, key, name)?;
    x.u64(v).ok_or_else(|| bad(key, &format!("field {name} is not a whole number from 0 to {}", u64::MAX)))
}

fn target(x: &Exact, v: &J, key: &str) -> Res<Target> {
    let kind: &str = field(v, key, "kind")?.as_str().ok_or_else(|| bad(key, "target kind is not text"))?;
    match kind {
        "gate" => {
            only(v, key, "target", &GATE_KEYS)?;
            let id: &str = field(v, key, "gate_id")?.as_str().ok_or_else(|| bad(key, "target gate_id is not text"))?;
            if id.trim().is_empty() {
                return Err(bad(key, "target gate_id is empty"));
            }
            let shutter: Option<u64> = match v.get("shutter_hash") {
                None => None,
                Some(_) => Some(hash(x, v, key, "shutter_hash")?),
            };
            let lock: Option<String> = match v.get("lock") {
                None => None,
                Some(l) => {
                    let s: &str = l.as_str().ok_or_else(|| bad(key, "target lock is not text"))?;
                    if !LOCKS.contains(&s) {
                        return Err(bad(key, &format!("target lock {s} is not one of {LOCKS:?}")));
                    }
                    Some(s.to_string())
                }
            };
            Ok(Target::Gate { gate_id: id.to_string(), shutter_hash: shutter, lock })
        }
        "chest" => {
            only(v, key, "target", &CHEST_KEYS)?;
            Ok(Target::Chest { chest_hash: hash(x, v, key, "chest_hash")? })
        }
        k => Err(bad(key, &format!("target kind {k} is not gate or chest"))),
    }
}

fn switch(v: &J, key: &str) -> Res<Option<SwitchSpot>> {
    if *v == J::Null {
        return Ok(None);
    }
    only(v, key, "switch", &["pos", "yaw"])?;
    let pos: [f32; 3] = vec3(field(v, key, "pos")?, key, "switch pos")?;
    let yaw: f32 = f32_of(field(v, key, "yaw")?, key, "switch yaw")?;
    Ok(Some(SwitchSpot { pos, yaw }))
}

fn counter(v: Option<&J>, key: &str) -> Res<Option<CounterSpot>> {
    let Some(v) = v else {
        return Ok(None);
    };
    if *v == J::Null {
        return Ok(None);
    }
    only(v, key, "counter", &["pos", "scale"])?;
    let pos: [f32; 3] = vec3(field(v, key, "pos")?, key, "counter pos")?;
    let scale: f32 = f32_of(field(v, key, "scale")?, key, "counter scale")?;
    if scale <= 0.0 {
        return Err(bad(key, &format!("counter scale {scale} is not above 0")));
    }
    Ok(Some(CounterSpot { pos, scale }))
}

fn valid_name(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn room(x: &Exact, key: &str, o: &J) -> Res<SilverRoom> {
    let parts: Vec<&str> = key.split('/').collect();
    if parts.len() != 2 || !parts.iter().all(|p| valid_name(p)) {
        return Err(bad(key, "the key is not <map>/<name> of letters, digits and _"));
    }
    only(o, key, "the room", &KEYS)?;
    for k in KEYS.iter().filter(|k| !OPTIONAL.contains(k)) {
        field(o, key, k)?;
    }
    let id: u64 = hash(x, o, key, "id")?;
    if id < 1 {
        return Err(bad(key, "field id is below 1"));
    }
    let map: &str = field(o, key, "map")?.as_str().ok_or_else(|| bad(key, "field map is not text"))?;
    if !valid_name(map) {
        return Err(bad(key, &format!("field map {map:?} is not letters, digits and _")));
    }
    if parts[0] != map {
        return Err(bad(key, &format!("the key's map {:?} is not field map {map:?}", parts[0])));
    }
    let room_no: Option<i32> = match field(o, key, "room")? {
        J::Null => None,
        J::Int(n) => Some(i32::try_from(*n).ok().filter(|r| *r >= 0).ok_or_else(|| bad(key, &format!("field room {n} is not from 0 to {}", i32::MAX)))?),
        _ => return Err(bad(key, "field room is not a whole number or null")),
    };
    let label: &str = field(o, key, "label")?.as_str().ok_or_else(|| bad(key, "field label is not text"))?;
    if label.trim().is_empty() {
        return Err(bad(key, "field label is empty"));
    }
    let list: &[J] = field(o, key, "spots")?.as_arr().ok_or_else(|| bad(key, "field spots is not a list"))?;
    if list.len() != SPOTS {
        return Err(bad(key, &format!("field spots has {} spots, not {SPOTS}", list.len())));
    }
    let mut spots: [[f32; 3]; SPOTS] = [[0.0; 3]; SPOTS];
    for (i, s) in list.iter().enumerate() {
        spots[i] = vec3(s, key, &format!("spot {}", i + 1))?;
    }
    let seconds: f32 = f32_of(field(o, key, "seconds")?, key, "field seconds")?;
    if !(MIN_SECONDS..=MAX_SECONDS).contains(&seconds) {
        return Err(bad(key, &format!("field seconds {seconds} is outside {MIN_SECONDS} to {MAX_SECONDS}")));
    }
    let notes: &[(String, J)] = field(o, key, "notes")?.as_obj().ok_or_else(|| bad(key, "field notes is not an object"))?;
    if let Some((k, _)) = notes.iter().find(|(_, v)| v.as_str().is_none()) {
        return Err(bad(key, &format!("note {k} is not text")));
    }
    let needs: bool = match o.get("needs_unshuffled_entrances") {
        None => false,
        Some(_) => flag_of(o, key, "needs_unshuffled_entrances")?,
    };
    let r: SilverRoom = SilverRoom {
        key: key.to_string(),
        id,
        map: map.to_string(),
        room: room_no,
        label: label.to_string(),
        target: target(x, field(o, key, "target")?, key)?,
        spots,
        timed: flag_of(o, key, "timed")?,
        seconds,
        switch: switch(field(o, key, "switch")?, key)?,
        counter: counter(o.get("counter"), key)?,
        needs_unshuffled_entrances: needs,
        shuffle: flag_of(o, key, "shuffle")?,
        enabled: flag_of(o, key, "enabled")?,
    };
    let longest: String = got_flags(&r)[GOT - 1].clone();
    if longest.len() > MAX_NAME {
        return Err(bad(key, &format!("saved flag {longest} is longer than {MAX_NAME} characters")));
    }
    Ok(r)
}

pub fn parse_rooms(json: &str) -> Res<Vec<SilverRoom>> {
    let root: J = js::parse(json).map_err(|e| E::Msg(format!("{ROOMS_FILE}: {e}")))?;
    let x: Exact = Exact::new(json, &root)?;
    let m: &[(String, J)] = root.as_obj().ok_or_else(|| E::Msg(format!("{ROOMS_FILE}: the file is not an object of rooms")))?;
    let mut out: Vec<SilverRoom> = Vec::new();
    for (k, o) in m {
        out.push(room(&x, k, o)?);
    }
    let mut ids: BS<u64> = BS::new();
    let mut labels: BS<String> = BS::new();
    for r in &out {
        if !ids.insert(r.id) {
            return Err(bad(&r.key, &format!("id {} is used by another room", r.id)));
        }
        if !labels.insert(r.label.trim().to_string()) {
            return Err(bad(&r.key, &format!("label {:?} is used by another room", r.label)));
        }
    }
    out.sort_by_key(|r| r.id);
    Ok(out)
}

#[cfg(test)]
thread_local! {
    static FIXTURE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
struct ResetFixture(Option<String>);

#[cfg(test)]
impl Drop for ResetFixture {
    fn drop(&mut self) {
        let prev: Option<String> = self.0.take();
        FIXTURE.with(|x| *x.borrow_mut() = prev);
    }
}

#[cfg(test)]
pub fn with_fixture<T>(json: &str, f: impl FnOnce() -> T) -> T {
    let prev: Option<String> = FIXTURE.with(|x| x.borrow_mut().replace(json.to_string()));
    let _reset: ResetFixture = ResetFixture(prev);
    f()
}

pub fn load_rooms() -> Res<Vec<SilverRoom>> {
    #[cfg(test)]
    if let Some(j) = FIXTURE.with(|x| x.borrow().clone()) {
        return parse_rooms(&j);
    }
    parse_rooms(ROOMS)
}

pub fn resolve_mode(shuffle_silver: bool, timed_gems: bool, untimed_gems: bool, room: &SilverRoom) -> Mode {
    if !room.enabled {
        Mode::Off
    } else if shuffle_silver && room.shuffle {
        Mode::Shuffled
    } else if !shuffle_silver && room.timed && timed_gems {
        Mode::Timed
    } else if !shuffle_silver && !room.timed && untimed_gems {
        Mode::Untimed
    } else {
        Mode::Off
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Switches {
    pub shuffle: bool,
    pub timed: bool,
    pub untimed: bool,
}

pub fn switches(settings: &Settings) -> Res<Switches> {
    let shuffle: bool = settings.flag(crate::slice::silver::SETTING)?;
    let timed: bool = settings.flag(crate::difficulty::gems::SETTING)?;
    let untimed: bool = match UNTIMED_SETTING {
        Some(id) => settings.flag(id)?,
        None => false,
    };
    Ok(Switches { shuffle, timed, untimed })
}

pub fn rooms_for(sw: Switches, rooms: &[SilverRoom]) -> Vec<ActiveRoom> {
    rooms
        .iter()
        .map(|r| ActiveRoom { room: r.clone(), mode: resolve_mode(sw.shuffle, sw.timed, sw.untimed, r) })
        .filter(|a| a.mode != Mode::Off)
        .collect()
}

pub fn active_rooms(settings: &Settings, rooms: &[SilverRoom]) -> Res<Vec<ActiveRoom>> {
    Ok(rooms_for(switches(settings)?, rooms))
}

pub fn default_switch(target_pos: [f32; 3], target_yaw: f32) -> SwitchSpot {
    SwitchSpot { pos: [target_pos[0] + SWITCH_AHEAD * target_yaw.sin(), target_pos[1], target_pos[2] + SWITCH_AHEAD * target_yaw.cos()], yaw: target_yaw }
}

pub fn switch_for(room: &SilverRoom, target_pos: [f32; 3], target_yaw: f32) -> Option<SwitchSpot> {
    if !room.timed {
        return None;
    }
    Some(room.switch.unwrap_or_else(|| default_switch(target_pos, target_yaw)))
}

pub fn won_flag(room: &SilverRoom) -> String {
    saved_flags::name(FLAG_KIND, &room.map, room.id)
}

pub fn got_flags(room: &SilverRoom) -> [String; GOT] {
    let won: String = won_flag(room);
    [format!("{won}_Got1"), format!("{won}_Got2"), format!("{won}_Got3"), format!("{won}_Got4")]
}

fn map_family(m: &str) -> &str {
    m.strip_suffix("_Child").or_else(|| m.strip_suffix("_Adult")).unwrap_or(m)
}

pub fn gate_matches_map(gate_id: &str, gate_map: &str, barrier_map: Option<&str>, room_map: &str) -> bool {
    if gate_map.is_empty() || room_map.is_empty() {
        return false;
    }
    let fam: &str = map_family(room_map);
    if gate_map != room_map && gate_map != fam && map_family(gate_map) != room_map {
        return false;
    }
    if room_map != fam {
        if let Some((prefix, _)) = gate_id.split_once('/') {
            if map_family(prefix) == fam && prefix != fam && prefix != room_map {
                return false;
            }
        }
        if let Some(bm) = barrier_map {
            return bm == room_map;
        }
    }
    true
}

pub fn claims(target: &Target) -> Vec<String> {
    match target {
        Target::Gate { gate_id, shutter_hash: None, lock: None } => vec![gate_id.clone()],
        Target::Gate { .. } => Vec::new(),
        Target::Chest { chest_hash } => crate::difficulty::gates::all().iter().filter(|g| g.target.chest() == Some(*chest_hash)).map(|g| g.key.clone()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::model::Value;
    use std::f32::consts::PI;

    const ONE: &str = r#"{
  "M/a": {
    "id": 3, "map": "M", "room": null, "label": "Room A",
    "target": TARGET,
    "spots": SPOTS_HERE,
    "timed": true, "seconds": SECS, "switch": null, "counter": null,
    "needs_unshuffled_entrances": false, "shuffle": true, "enabled": true, "notes": {}
  }
}"#;
    const FIVE: &str = "[[1, 2, 3], [4, 5, 6], [7, 8, 9], [1.5, 2.5, 3.5], [0, 0, 0]]";
    const GATE: &str = r#"{"kind": "gate", "gate_id": "M/g", "shutter_hash": 18446744073709551615, "lock": "LockPlusZ"}"#;

    fn doc(target: &str, spots: &str, secs: &str) -> String {
        ONE.replace("TARGET", target).replace("SPOTS_HERE", spots).replace("SECS", secs)
    }

    fn ok() -> String {
        doc(GATE, FIVE, "20.0")
    }

    fn body() -> String {
        let all: String = ok();
        let start: usize = all.find("{\n    ").unwrap();
        let end: usize = all.rfind('}').unwrap();
        all[start..end].trim_end().to_string()
    }

    fn err(json: &str) -> String {
        parse_rooms(json).unwrap_err().to_string()
    }

    fn sample(enabled: bool, shuffle: bool, timed: bool) -> SilverRoom {
        let mut r: SilverRoom = parse_rooms(&ok()).unwrap().remove(0);
        r.enabled = enabled;
        r.shuffle = shuffle;
        r.timed = timed;
        r
    }

    fn settings(shuffle: bool, timed: bool) -> Settings {
        let mut s: Settings = Settings::default();
        s.set(crate::slice::silver::SETTING, Value::Bool(shuffle)).unwrap();
        s.set(crate::difficulty::gems::SETTING, Value::Bool(timed)).unwrap();
        s
    }

    #[test]
    fn the_shipped_file_has_the_kokiri_chest_and_the_well_door_in_id_order() {
        let rs: Vec<SilverRoom> = load_rooms().unwrap();
        assert_eq!(rs.iter().map(|r| r.id).collect::<Vec<u64>>(), vec![1, 2]);
        let k: &SilverRoom = &rs[0];
        assert_eq!((k.key.as_str(), k.map.as_str(), k.room), ("KokiriForest_Child/sword_chest", "KokiriForest_Child", None));
        assert_eq!(k.target, Target::Chest { chest_hash: crate::difficulty::gems::KOKIRI_SWORD_CHEST });
        assert_eq!((k.timed, k.seconds, k.shuffle, k.enabled), (true, 20.0, false, true));
        let w: &SilverRoom = &rs[1];
        assert_eq!((w.map.as_str(), w.room, w.needs_unshuffled_entrances), ("BottomOfTheWell", Some(6), true));
        assert_eq!(w.target, Target::Gate { gate_id: "BottomOfTheWell/BottomOfTheWell_Level_Room_02_Prefab_7ec0".to_string(), shutter_hash: Some(crate::difficulty::gems::WELL_DOOR), lock: Some("LockMinusZ".to_string()) });
        assert!(rs.iter().all(|r| r.switch.is_some() && r.counter.is_some()));
    }

    #[test]
    fn hashes_above_the_signed_range_are_read_exactly() {
        let big: u64 = 16757992849254467386;
        assert!(big > i64::MAX as u64 && (big as f64) as u64 != big, "the value a float would round");
        let rs: Vec<SilverRoom> = parse_rooms(&doc(&format!(r#"{{"kind": "chest", "chest_hash": {big}}}"#), FIVE, "20.0")).unwrap();
        assert_eq!(rs[0].target, Target::Chest { chest_hash: big });
        let g: Vec<SilverRoom> = parse_rooms(&ok()).unwrap();
        assert_eq!(g[0].target, Target::Gate { gate_id: "M/g".to_string(), shutter_hash: Some(u64::MAX), lock: Some("LockPlusZ".to_string()) });
        let s: String = doc(r#"{"kind": "chest", "chest_hash": 7, "x": "1, 2 \" 3"}"#, FIVE, "20.0");
        assert!(err(&s).contains("unknown field x"), "a number inside text does not shift the count: {}", err(&s));
    }

    #[test]
    fn the_rooms_come_out_sorted_by_id_whatever_the_file_order() {
        let body: String = body();
        let two: String = format!("{{\"M/a\": {body}, \"M/b\": {}}}", body.replace("\"id\": 3", "\"id\": 2").replace("Room A", "Room B"));
        let rs: Vec<SilverRoom> = parse_rooms(&two).unwrap();
        assert_eq!(rs.iter().map(|r| (r.id, r.key.as_str())).collect::<Vec<(u64, &str)>>(), vec![(2, "M/b"), (3, "M/a")], "M/b comes second in the file");
    }

    #[test]
    fn bad_rooms_are_refused_with_the_reason() {
        let four: &str = "[[1, 2, 3], [4, 5, 6], [7, 8, 9], [0, 0, 0]]";
        let six: &str = "[[1, 2, 3], [4, 5, 6], [7, 8, 9], [0, 0, 0], [1, 1, 1], [2, 2, 2]]";
        assert!(err(&doc(GATE, four, "20.0")).contains("has 4 spots, not 5"));
        assert!(err(&doc(GATE, six, "20.0")).contains("has 6 spots, not 5"));
        assert!(err(&doc(GATE, "[[1, 2], [4, 5, 6], [7, 8, 9], [0, 0, 0], [1, 1, 1]]", "20.0")).contains("spot 1 has 2 numbers"));
        assert!(err(&doc(GATE, "[[1e300, 2, 3], [4, 5, 6], [7, 8, 9], [0, 0, 0], [1, 1, 1]]", "20.0")).contains("spot 1 is not a finite number"));
        assert!(err(&doc(GATE, "[[1e999, 2, 3], [4, 5, 6], [7, 8, 9], [0, 0, 0], [1, 1, 1]]", "20.0")).contains("number out of range"));
        assert!(err(&doc(GATE, "[[NaN, 2, 3], [4, 5, 6], [7, 8, 9], [0, 0, 0], [1, 1, 1]]", "20.0")).contains(ROOMS_FILE));
        assert!(err(&doc(GATE, FIVE, "9.5")).contains("outside 10 to 300"));
        assert!(err(&doc(GATE, FIVE, "300.5")).contains("outside 10 to 300"));
        assert!(err(&doc(GATE, FIVE, "1e300")).contains("not a finite number"));
        assert!(parse_rooms(&doc(GATE, FIVE, "10")).is_ok() && parse_rooms(&doc(GATE, FIVE, "300")).is_ok());
        assert!(err(&ok().replace("Room A", "  ")).contains("label is empty"));
        assert!(err(&ok().replace("\"id\": 3", "\"id\": 0")).contains("id is below 1"));
        assert!(err(&ok().replace("\"id\": 3", "\"id\": -1")).contains("field id is not a whole number"));
        assert!(err(&ok().replace("\"room\": null", "\"room\": -1")).contains("field room -1"));
        assert!(err(&ok().replace("\"timed\": true, ", "")).contains("field timed is missing"));
        assert!(err(&ok().replace("\"notes\": {}", "\"notes\": {}, \"extra\": 1")).contains("unknown field extra"));
        assert!(err(&ok().replace("\"M/a\"", "\"Ma\"")).contains("<map>/<name>"));
        assert!(err(&doc(r#"{"kind": "gate"}"#, FIVE, "20.0")).contains("gate_id is missing"));
        assert!(err(&doc(r#"{"kind": "gate", "gate_id": " "}"#, FIVE, "20.0")).contains("gate_id is empty"));
        assert!(err(&doc(r#"{"kind": "gate", "gate_id": "M/g", "lock": "Up"}"#, FIVE, "20.0")).contains("lock Up"));
        assert!(err(&doc(r#"{"kind": "chest"}"#, FIVE, "20.0")).contains("chest_hash is missing"));
        assert!(err(&doc(r#"{"kind": "chest", "chest_hash": 1.5}"#, FIVE, "20.0")).contains("chest_hash is not a whole number"));
        assert!(err(&doc(r#"{"kind": "chest", "chest_hash": 18446744073709551616}"#, FIVE, "20.0")).contains("chest_hash is not a whole number"));
        assert!(err(&doc(r#"{"kind": "chest", "chest_hash": 1, "gate_id": "M/g"}"#, FIVE, "20.0")).contains("unknown field gate_id"));
        assert!(err(&doc(r#"{"kind": "door"}"#, FIVE, "20.0")).contains("kind door is not gate or chest"));
        assert!(err(&doc(r#"{"gate_id": "M/g"}"#, FIVE, "20.0")).contains("field kind is missing"));
        assert!(err(&ok().replace("\"counter\": null", "\"counter\": {\"pos\": [0, 0, 0], \"scale\": 0}")).contains("counter scale 0"));
        assert!(err(&ok().replace("\"switch\": null", "\"switch\": {\"pos\": [0, 0, 0]}")).contains("field yaw is missing"));
        let big: String = "M".repeat(MAX_NAME);
        let long: String = ok().replace("\"map\": \"M\"", &format!("\"map\": \"{big}\"")).replace("\"M/a\"", &format!("\"{big}/a\""));
        assert!(err(&long).contains("longer than 64 characters"));
    }

    #[test]
    fn the_key_names_the_same_map_as_the_map_field() {
        let other: String = ok().replace("\"M/a\"", "\"N/a\"");
        assert!(err(&other).contains("the key's map \"N\" is not field map \"M\""), "{}", err(&other));
        let both: String = ok().replace("\"M/a\"", "\"N/a\"").replace("\"map\": \"M\"", "\"map\": \"N\"");
        assert_eq!(parse_rooms(&both).unwrap()[0].map, "N");
    }

    #[test]
    fn two_rooms_may_not_share_an_id_or_a_label() {
        let body: String = body();
        let two = |b: &str| format!("{{\"M/a\": {body}, \"M/b\": {b}}}");
        assert!(err(&two(&body.replace("Room A", "Room B"))).contains("id 3 is used by another room"));
        assert!(err(&two(&body.replace("\"id\": 3", "\"id\": 4").replace("Room A", " Room A "))).contains("label \" Room A \" is used"));
        assert_eq!(parse_rooms(&two(&body.replace("\"id\": 3", "\"id\": 4").replace("Room A", "Room B"))).unwrap().len(), 2);
    }

    #[test]
    fn optional_fields_may_be_left_out() {
        let r: SilverRoom = parse_rooms(&ok().replace("\"counter\": null,", "").replace("\"needs_unshuffled_entrances\": false,", "")).unwrap().remove(0);
        assert_eq!((r.counter, r.needs_unshuffled_entrances), (None, false));
        let c: SilverRoom = parse_rooms(&ok().replace("\"counter\": null", "\"counter\": {\"pos\": [1, 2, 3], \"scale\": 0.5}")).unwrap().remove(0);
        assert_eq!(c.counter, Some(CounterSpot { pos: [1.0, 2.0, 3.0], scale: 0.5 }));
    }

    #[test]
    fn the_parser_accepts_the_fields_the_schema_names() {
        let schema: J = js::parse(include_str!("../../../data/schemas/silver_rupee_rooms.schema.json")).unwrap();
        let room: &J = schema.get("$defs").and_then(|d| d.get("room")).unwrap();
        let mut props: Vec<&str> = room.get("properties").unwrap().as_obj().unwrap().iter().map(|(k, _)| k.as_str()).collect();
        props.sort();
        let mut ours: Vec<&str> = KEYS.to_vec();
        ours.sort();
        assert_eq!(props, ours);
        let mut req: Vec<&str> = room.get("required").unwrap().as_arr().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        req.sort();
        let mut must: Vec<&str> = KEYS.iter().copied().filter(|k| !OPTIONAL.contains(k)).collect();
        must.sort();
        assert_eq!(req, must);
        let defs: &J = schema.get("$defs").unwrap();
        let keys_of = |n: &str| -> Vec<String> { defs.get(n).unwrap().get("properties").unwrap().as_obj().unwrap().iter().map(|(k, _)| k.clone()).collect() };
        assert_eq!(keys_of("gate_target"), GATE_KEYS.to_vec());
        assert_eq!(keys_of("chest_target"), CHEST_KEYS.to_vec());
        let locks: Vec<&str> = defs.get("gate_target").and_then(|g| g.get("properties")).and_then(|p| p.get("lock")).and_then(|l| l.get("enum")).unwrap().as_arr().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(locks, LOCKS.to_vec());
        let secs: &J = room.get("properties").and_then(|p| p.get("seconds")).unwrap();
        assert_eq!((secs.get("minimum").unwrap().as_f64(), secs.get("maximum").unwrap().as_f64()), (Some(MIN_SECONDS as f64), Some(MAX_SECONDS as f64)));
    }

    #[test]
    fn every_row_of_the_mode_table() {
        let mut counts: [usize; 4] = [0; 4];
        for bits in 0u8..64 {
            let b = |i: u8| bits & (1 << i) != 0;
            let (enabled, shuffle, timed, s_on, t_on, u_on): (bool, bool, bool, bool, bool, bool) = (b(0), b(1), b(2), b(3), b(4), b(5));
            let want: Mode = if !enabled {
                Mode::Off
            } else if s_on && shuffle {
                Mode::Shuffled
            } else if s_on {
                Mode::Off
            } else if timed && t_on {
                Mode::Timed
            } else if !timed && u_on {
                Mode::Untimed
            } else {
                Mode::Off
            };
            let r: SilverRoom = sample(enabled, shuffle, timed);
            let got: Mode = resolve_mode(s_on, t_on, u_on, &r);
            assert_eq!(got, want, "enabled {enabled} shuffle {shuffle} timed {timed} | shuffle_silver {s_on} timed_gems {t_on} untimed {u_on}");
            counts[[Mode::Shuffled, Mode::Timed, Mode::Untimed, Mode::Off].iter().position(|m| *m == got).unwrap()] += 1;
        }
        assert_eq!(counts, [8, 4, 4, 48], "shuffled needs 3 bits set, timed and untimed 4 bits each, the rest off");
        assert_eq!(resolve_mode(true, true, true, &sample(true, true, true)), Mode::Shuffled, "the shuffle overrides the timer");
        assert_eq!(resolve_mode(true, true, true, &sample(true, false, true)), Mode::Off, "a seed with the shuffle on times no room");
        assert_eq!(resolve_mode(false, false, false, &sample(true, true, true)), Mode::Off, "both settings off: off");
    }

    #[test]
    fn active_rooms_follow_the_settings() {
        let rs: Vec<SilverRoom> = vec![sample(true, true, true), SilverRoom { id: 4, label: "B".to_string(), ..sample(true, false, true) }, SilverRoom { id: 5, label: "C".to_string(), ..sample(true, true, false) }, SilverRoom { id: 6, label: "D".to_string(), ..sample(false, true, true) }];
        let modes = |s: &Settings| -> Vec<(u64, Mode)> { active_rooms(s, &rs).unwrap().iter().map(|a| (a.room.id, a.mode)).collect() };
        assert_eq!(modes(&Settings::default()), Vec::new(), "both off by default: no room");
        assert_eq!(modes(&settings(false, false)), Vec::new());
        assert_eq!(modes(&settings(false, true)), vec![(3, Mode::Timed), (4, Mode::Timed)]);
        assert_eq!(modes(&settings(true, false)), vec![(3, Mode::Shuffled), (5, Mode::Shuffled)]);
        assert_eq!(modes(&settings(true, true)), vec![(3, Mode::Shuffled), (5, Mode::Shuffled)], "the shuffle beats the timer and a shuffled seed times nothing");
        assert_eq!(UNTIMED_SETTING, None, "no untimed setting yet: untimed rooms are only shuffled (spec 8.1)");
        let real: Vec<SilverRoom> = load_rooms().unwrap();
        assert_eq!(active_rooms(&settings(false, true), &real).unwrap().iter().map(|a| a.room.id).collect::<Vec<u64>>(), vec![1, 2]);
        assert!(active_rooms(&settings(true, false), &real).unwrap().is_empty(), "the shipped rooms are not shuffled");
    }

    #[test]
    fn the_default_switch_stands_two_and_a_half_metres_ahead_at_the_same_height() {
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-5);
        let t: [f32; 3] = [10.0, 5.0, -3.0];
        let s0: SwitchSpot = default_switch(t, 0.0);
        assert!(close(s0.pos, [10.0, 5.0, -0.5]) && s0.yaw == 0.0, "{s0:?}");
        let s1: SwitchSpot = default_switch(t, PI / 2.0);
        assert!(close(s1.pos, [12.5, 5.0, -3.0]) && s1.yaw == PI / 2.0, "{s1:?}");
        let s2: SwitchSpot = default_switch(t, PI);
        assert!(close(s2.pos, [10.0, 5.0, -5.5]) && s2.yaw == PI, "{s2:?}");
        let r: SilverRoom = sample(true, false, true);
        assert_eq!(switch_for(&r, t, 0.0), Some(s0));
        let own: SwitchSpot = SwitchSpot { pos: [1.0, 2.0, 3.0], yaw: 0.5 };
        assert_eq!(switch_for(&SilverRoom { switch: Some(own), ..r.clone() }, t, 0.0), Some(own));
        assert_eq!(switch_for(&SilverRoom { timed: false, ..r }, t, 0.0), None);
    }

    #[test]
    fn the_saved_flags_keep_the_old_names_and_fit_the_save() {
        let rs: Vec<SilverRoom> = load_rooms().unwrap();
        assert_eq!(won_flag(&rs[0]), "Ootrr_Gems_KokiriForest_Child_0000000000000001");
        assert_eq!(won_flag(&rs[1]), "Ootrr_Gems_BottomOfTheWell_0000000000000002");
        assert_eq!(got_flags(&rs[1])[0], "Ootrr_Gems_BottomOfTheWell_0000000000000002_Got1");
        assert_eq!(got_flags(&rs[1])[3], "Ootrr_Gems_BottomOfTheWell_0000000000000002_Got4");
        for r in &rs {
            let mut all: Vec<String> = got_flags(r).to_vec();
            all.push(won_flag(r));
            for n in &all {
                assert!(n.len() <= MAX_NAME && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'), "{n}");
            }
            all.sort();
            all.dedup();
            assert_eq!(all.len(), GOT + 1);
        }
    }

    #[test]
    fn with_fixture_clears_after_a_panic() {
        let r: std::thread::Result<()> = std::panic::catch_unwind(|| {
            with_fixture("{}", || panic!("boom"));
        });
        assert!(r.is_err());
        let rs: Vec<SilverRoom> = load_rooms().unwrap();
        let expected: Vec<SilverRoom> = parse_rooms(ROOMS).unwrap();
        assert_eq!(rs, expected);
    }

    #[test]
    fn a_room_claims_its_barrier_gate_and_any_enemy_gate_on_its_chest_but_no_door() {
        let wall: Target = Target::Gate { gate_id: "extra/gate_06".to_string(), shutter_hash: None, lock: None };
        assert_eq!(claims(&wall), vec!["extra/gate_06".to_string()]);
        assert_eq!(claims(&Target::Chest { chest_hash: 0x10266fe15a73cb29 }), vec!["extra/gate_24".to_string()]);
        assert!(claims(&Target::Chest { chest_hash: 1 }).is_empty());
        let door: Target = Target::Gate { gate_id: "M/g".to_string(), shutter_hash: Some(1), lock: Some("LockPlusZ".to_string()) };
        assert!(claims(&door).is_empty());
    }

    #[test]
    fn gate_matches_map_handles_overworld_ages_and_dungeons() {
        assert!(gate_matches_map("extra/gate_06", "KokiriForest", Some("KokiriForest_Child"), "KokiriForest_Child"));
        assert!(!gate_matches_map("extra/gate_06", "KokiriForest", Some("KokiriForest_Child"), "KokiriForest_Adult"));
        assert!(gate_matches_map("KokiriForest_Child/HidingHole_Level_Hole_01_Prefab_8f2e", "KokiriForest", None, "KokiriForest_Child"));
        assert!(!gate_matches_map("KokiriForest_Child/HidingHole_Level_Hole_01_Prefab_8f2e", "KokiriForest", None, "KokiriForest_Adult"));
        assert!(gate_matches_map("extra/gate_01", "SacredForestMeadow", Some("SacredForestMeadow_Child"), "SacredForestMeadow_Child"));
        assert!(!gate_matches_map("extra/gate_01", "SacredForestMeadow", Some("SacredForestMeadow_Child"), "KokiriForest_Child"));
        assert!(gate_matches_map("extra/gate_23", "InsideGanonCastle", Some("InsideGanonCastle"), "InsideGanonCastle"));
        assert!(gate_matches_map("BottomOfTheWell/door", "BottomOfTheWell", None, "BottomOfTheWell"));
        assert!(gate_matches_map("extra/gate_06", "KokiriForest", None, "KokiriForest_Child"));
        assert!(!gate_matches_map("extra/gate_06", "KokiriForest_Child", None, "KokiriForest_Adult"));
        assert!(!gate_matches_map("extra/gate_06", "", None, "KokiriForest_Child"));
        assert!(!gate_matches_map("extra/gate_06", "KokiriForest", None, ""));
    }
}
