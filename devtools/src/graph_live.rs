use std::cmp::Ordering as Cmp;
use std::collections::{BTreeMap as BM, BTreeSet as BS, HashMap as HM, VecDeque as VD};
use std::time::{Duration as Dur, Instant as Inst};

use ootrr_core::json::Json;
use ootrr_core::murmur::murmur3_32 as mm;

use crate::flag_watch::MAX_WANT;

const KEPT: usize = 4000;
const ROUND: Dur = Dur::from_millis(250);
const RELIST: Dur = Dur::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Side {
    In,
    Out,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Bool,
    Int,
    Float,
}

pub(crate) fn plug(t: i64) -> Option<(Side, Kind)> {
    match t {
        0 => Some((Side::In, Kind::Bool)),
        1 => Some((Side::In, Kind::Int)),
        2 => Some((Side::In, Kind::Float)),
        7 => Some((Side::Out, Kind::Bool)),
        8 => Some((Side::Out, Kind::Int)),
        9 => Some((Side::Out, Kind::Float)),
        _ => None,
    }
}

fn arr(v: Option<&Json>) -> &[Json] {
    v.and_then(Json::as_arr).unwrap_or(&[])
}

#[derive(Default)]
pub(crate) struct Pins {
    pub(crate) names: HM<(u32, Side), String>,
    pub(crate) wired: BS<String>,
}

#[derive(Default)]
pub(crate) struct Group {
    pub(crate) actors: BM<String, Vec<String>>,
    pub(crate) pins: BM<String, Pins>,
    pub(crate) flags: BM<String, (String, u32)>,
    gyaml: BM<String, String>,
}

impl Group {
    pub(crate) fn of(rec: &Json) -> Group {
        let mut g: Group = Group::default();
        for n in arr(rec.get("nodes")) {
            let Some(id) = n.get("id").and_then(Json::as_str) else {
                continue;
            };
            if let Some(p) = n.get("actor").and_then(|a| a.get("dec_hash")).and_then(Json::as_str) {
                g.actors.entry(p.to_string()).or_default().push(id.to_string());
                if let Some(gy) = n.get("actor").and_then(|a| a.get("gyaml")).and_then(Json::as_str) {
                    g.gyaml.insert(p.to_string(), gy.to_string());
                }
                let mut ps: Pins = Pins::default();
                for (k, side) in [("ins", Side::In), ("outs", Side::Out)] {
                    for pin in arr(n.get(k)) {
                        if let Some(nm) = pin.get("name").and_then(Json::as_str) {
                            ps.names.insert((mm(nm.as_bytes(), 0), side), nm.to_string());
                        }
                    }
                }
                g.pins.insert(id.to_string(), ps);
            }
            for (k, v) in n.get("params").and_then(Json::as_obj).unwrap_or(&[]) {
                if let Some(f) = v.as_str().filter(|f| k.starts_with("GameDataName") && !f.is_empty()) {
                    g.flags.insert(id.to_string(), (f.to_string(), mm(f.as_bytes(), 0)));
                }
            }
        }
        for w in arr(rec.get("wires")) {
            if let [Json::Str(id), Json::Str(pin)] = arr(w.get("to")) {
                if let Some(ps) = g.pins.get_mut(id) {
                    ps.wired.insert(pin.clone());
                }
            }
        }
        g
    }

    pub(crate) fn hexes(&self) -> Vec<String> {
        let mut v: Vec<String> = self.flags.values().map(|(_, h)| format!("0x{h:08x}")).collect();
        v.sort();
        v.dedup();
        v.truncate(MAX_WANT);
        v
    }

    pub(crate) fn values(&self, node: &str, reply: &Json) -> BM<String, Json> {
        let mut out: BM<String, Json> = BM::new();
        let Some(ps) = self.pins.get(node) else {
            return out;
        };
        for e in arr(reply.get("list")) {
            let key: Option<u32> = e.get("key").and_then(Json::as_str).and_then(|s| s.strip_prefix("0x")).and_then(|h| u32::from_str_radix(h, 16).ok());
            let (Some(key), Some(t)) = (key, e.get("plug_type").and_then(Json::as_i64)) else {
                continue;
            };
            let Some((side, kind)) = plug(t) else {
                continue;
            };
            let Some(name) = ps.names.get(&(key ^ t as u32, side)) else {
                continue;
            };
            if kind == Kind::Bool && side == Side::In && !ps.wired.contains(name) {
                continue;
            }
            let s32: Option<i64> = e.get("s32").and_then(Json::as_i64);
            let v: Option<Json> = match (kind, side) {
                (Kind::Bool, _) => e.get("value").and_then(Json::as_i64).map(|v| Json::Bool(v != 0)),
                (Kind::Int, _) => s32.map(Json::Int),
                (Kind::Float, Side::In) => s32.map(|v| Json::Num(f64::from(f32::from_bits(v as i32 as u32)))),
                (Kind::Float, Side::Out) => e.get("f32").and_then(Json::as_f64).map(Json::Num),
            };
            if let Some(v) = v {
                out.insert(name.clone(), v);
            }
        }
        out
    }
}

struct Change {
    seq: u64,
    t: i64,
    node: String,
    pin: String,
    old: Json,
    new: Json,
}

#[derive(Default)]
pub(crate) struct Live {
    seq: u64,
    keys: HM<String, String>,
    nodes: BM<String, (BM<String, Json>, i64)>,
    log: VD<Change>,
}

impl Live {
    pub(crate) fn read(&mut self, g: &Group, placement: &str, actor: &str, reply: &Json, t: i64) {
        let fresh: bool = self.keys.insert(placement.to_string(), actor.to_string()).is_some_and(|k| k != actor);
        for id in g.actors.get(placement).map(Vec::as_slice).unwrap_or(&[]) {
            self.set(id, g.values(id, reply), fresh, t);
        }
    }

    pub(crate) fn flag(&mut self, g: &Group, hash: u32, v: &Json, t: i64) {
        let ids: Vec<String> = g.flags.iter().filter(|(_, (_, h))| *h == hash).map(|(id, _)| id.clone()).collect();
        for id in ids {
            self.set(&id, BM::from([("value".to_string(), v.clone())]), false, t);
        }
    }

    pub(crate) fn forget(&mut self, g: &Group, placement: &str) {
        self.keys.remove(placement);
        for id in g.actors.get(placement).map(Vec::as_slice).unwrap_or(&[]) {
            self.nodes.remove(id);
        }
    }

    pub(crate) fn keep(&mut self, g: &Group, present: &BS<String>) {
        for p in g.actors.keys().filter(|p| !present.contains(*p)) {
            self.forget(g, p);
        }
    }

    fn set(&mut self, id: &str, new: BM<String, Json>, fresh: bool, t: i64) {
        let had: BM<String, Json> = self.nodes.remove(id).filter(|_| !fresh).map(|(p, _)| p).unwrap_or_default();
        for (pin, v) in &new {
            if let Some(old) = had.get(pin).filter(|o| *o != v) {
                self.seq += 1;
                self.log.push_back(Change { seq: self.seq, t, node: id.to_string(), pin: pin.clone(), old: old.clone(), new: v.clone() });
            }
        }
        while self.log.len() > KEPT {
            self.log.pop_front();
        }
        self.nodes.insert(id.to_string(), (new, t));
    }

    pub(crate) fn json(&self, g: &Group, since: u64) -> Json {
        let since: u64 = if since > self.seq { 0 } else { since };
        let mut nodes: Json = Json::obj();
        for (id, (pins, t)) in &self.nodes {
            let mut n: Json = match g.flags.get(id) {
                Some((name, _)) => Json::obj().with("flag", name.as_str().into()).with("value", pins.get("value").cloned().unwrap_or(Json::Null)),
                None => Json::obj().with("pins", Json::Obj(pins.iter().map(|(k, v)| (k.clone(), v.clone())).collect())),
            };
            n.put("t", Json::Int(*t));
            nodes.put(id, n);
        }
        let changes: Vec<Json> = self
            .log
            .iter()
            .filter(|c| c.seq > since)
            .map(|c| {
                Json::obj()
                    .with("seq", Json::Int(c.seq as i64))
                    .with("t", Json::Int(c.t))
                    .with("node", c.node.as_str().into())
                    .with("pin", c.pin.as_str().into())
                    .with("old", c.old.clone())
                    .with("new", c.new.clone())
            })
            .collect();
        Json::obj().with("seq", Json::Int(self.seq as i64)).with("nodes", nodes).with("changes", Json::Arr(changes))
    }
}

pub(crate) struct Row {
    key: String,
    placement: String,
    distance: Option<f64>,
}

#[derive(Default)]
pub(crate) struct Listed {
    rows: Vec<Row>,
    pub(crate) capped: bool,
}

impl Listed {
    pub(crate) fn of(result: &Json) -> Listed {
        let mut rows: Vec<Row> = Vec::new();
        for a in arr(result.get("actors")) {
            if let (Some(k), Some(p)) = (a.get("key").and_then(Json::as_str), a.get("placement").and_then(Json::as_str)) {
                rows.push(Row { key: k.to_string(), placement: p.to_string(), distance: a.get("distance").and_then(Json::as_f64) });
            }
        }
        Listed { rows, capped: result.get("capped").and_then(Json::as_bool) == Some(true) }
    }
}

pub(crate) type Groups = Vec<(String, Group)>;

const PROXY: &str = "EventProxyRequestActor";

fn nearer(a: Option<f64>, b: Option<f64>) -> Cmp {
    match (a, b) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => Cmp::Less,
        (None, Some(_)) => Cmp::Greater,
        (None, None) => Cmp::Equal,
    }
}

pub(crate) fn active(groups: &[(String, Group)], l: &Listed, changed: &HM<u32, i64>) -> Vec<Json> {
    let mut near: HM<&str, Option<f64>> = HM::new();
    for r in &l.rows {
        let d: &mut Option<f64> = near.entry(r.placement.as_str()).or_insert(r.distance);
        if nearer(r.distance, *d) == Cmp::Less {
            *d = r.distance;
        }
    }
    let mut out: Vec<(Option<f64>, &str, Json)> = Vec::new();
    for (key, g) in groups {
        let mut on: Vec<(Option<f64>, &str)> = g.actors.keys().filter_map(|p| near.get(p.as_str()).map(|d| (*d, p.as_str()))).collect();
        on.sort_by(|a, b| nearer(a.0, b.0));
        let Some(&(distance, first)) = on.first() else {
            continue;
        };
        let name = |p: &str| g.gyaml.get(p).map_or("", String::as_str);
        let actor: &str = on.iter().map(|(_, p)| name(p)).find(|n| *n != PROXY).unwrap_or_else(|| name(first));
        let last: Option<i64> = g.flags.values().filter_map(|(_, h)| changed.get(h)).max().copied();
        let j: Json = Json::obj()
            .with("key", key.as_str().into())
            .with("actor", actor.into())
            .with("loaded", Json::Int(on.len() as i64))
            .with("of", Json::Int(g.actors.len() as i64))
            .with("distance", distance.map_or(Json::Null, Json::Num))
            .with("changed", last.map_or(Json::Null, Json::Int));
        out.push((distance, key.as_str(), j));
    }
    out.sort_by(|a, b| nearer(a.0, b.0).then_with(|| a.1.cmp(b.1)));
    out.into_iter().map(|(_, _, j)| j).collect()
}

#[derive(Debug, PartialEq)]
pub(crate) enum Step {
    List,
    Read(String, String),
    Wait,
}

pub(crate) struct Reader {
    pub(crate) id: String,
    rows: Vec<(String, String)>,
    done: BS<String>,
    round: Option<Inst>,
    list: bool,
    listed_at: Option<Inst>,
    map: Option<String>,
    tried: BS<String>,
    gone: BM<String, String>,
}

impl Reader {
    pub(crate) fn new(id: &str) -> Reader {
        Reader { id: id.to_string(), rows: Vec::new(), done: BS::new(), round: None, list: true, listed_at: None, map: None, tried: BS::new(), gone: BM::new() }
    }

    pub(crate) fn next(&mut self, map: Option<&str>, now: Inst) -> Step {
        if self.map.as_deref() != map {
            self.map = map.map(str::to_string);
            self.gone.clear();
            self.list = true;
        }
        if self.list || self.listed_at.is_some_and(|t| now.duration_since(t) >= RELIST) {
            return Step::List;
        }
        let mut row: Option<&(String, String)> = self.rows.iter().find(|(k, _)| !self.done.contains(k));
        if row.is_none() {
            if self.round.is_some_and(|r| now.duration_since(r) < ROUND) {
                return Step::Wait;
            }
            self.done.clear();
            row = self.rows.first();
        }
        let Some((k, p)) = row.cloned() else {
            return Step::Wait;
        };
        if self.done.is_empty() {
            self.round = Some(now);
        }
        self.done.insert(k.clone());
        Step::Read(k, p)
    }

    pub(crate) fn on_map(&mut self, map: &str) {
        self.map = Some(map.to_string());
    }

    pub(crate) fn refused(&mut self, now: Inst) {
        (self.list, self.listed_at) = (false, Some(now));
    }

    pub(crate) fn listed(&mut self, g: &Group, l: &Listed, now: Inst) -> BS<String> {
        self.rows.clear();
        for r in &l.rows {
            if g.actors.contains_key(&r.placement) && self.gone.get(&r.placement) != Some(&r.key) {
                self.rows.push((r.key.clone(), r.placement.clone()));
            }
        }
        let present: BS<String> = self.rows.iter().map(|(_, p)| p.clone()).collect();
        self.tried.retain(|p| present.contains(p));
        (self.list, self.listed_at) = (false, Some(now));
        present
    }

    pub(crate) fn found(&mut self, placement: &str) {
        self.tried.remove(placement);
    }

    pub(crate) fn missing(&mut self, key: &str, placement: &str) -> bool {
        if self.tried.insert(placement.to_string()) {
            self.list = true;
            return false;
        }
        self.tried.remove(placement);
        self.gone.insert(placement.to_string(), key.to_string());
        self.rows.retain(|(_, p)| p != placement);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ootrr_core::json::parse;

    const GORON: &str = "8605079872767834211";

    fn group() -> Group {
        let rec: Json = parse(
            r#"{"nodes":[
 {"id":"1","params":{"Logic_Create":true},"ins":[{"name":"IsForceArrived"},{"name":"Logic_Create"},{"name":"SyncPlayASFrame"}],
  "outs":[{"name":"IsArrived"},{"name":"ActionType"},{"name":"PlayingASFrame"}],"actor":{"gyaml":"Npc_Goron_006_Child","dec_hash":"8605079872767834211"}},
 {"id":"2/0","params":{},"ins":[],"outs":[{"name":"IsArrived"}],"actor":{"gyaml":"Npc_Goron_006_Child","dec_hash":"8605079872767834211"}},
 {"id":"5","params":{"GameDataArrayIndex":-1,"GameDataNameBool":"GoronCity_BombHitsGoron006"},"ins":[{"name":"GameDataNameBool"}],"outs":[{"name":"Bool"}]},
 {"id":"6","params":{"UpdateOnce":false},"ins":[{"name":"BoolMulti"}],"outs":[{"name":"True"}]}],
 "wires":[{"from":["5","Bool"],"to":["6","BoolMulti"],"kind":"signal"},{"from":["6","True"],"to":["1","IsForceArrived"],"kind":"signal"}]}"#,
        )
        .unwrap();
        Group::of(&rec)
    }

    fn reply(arrived: i64, action: i64) -> Json {
        parse(&format!(
            r#"{{"id":59,"ok":true,"frame":5779,"actor":"310.1","list":[
 {{"bool":false,"f32":0.0,"key":"0xfdd8afd1","plug_type":7,"s32":{arrived},"value":{arrived}}},
 {{"f32":0.0,"key":"0x0aba75d6","plug_type":0,"s32":1,"value":1}},
 {{"f32":0.0,"key":"0xf6992f62","plug_type":0,"s32":1,"value":1}},
 {{"f32":0.0,"key":"0x234f4f1c","plug_type":8,"s32":{action},"value":{action}}},
 {{"f32":0.0,"key":"0xbd7beb2f","plug_type":2,"s32":-1082130432,"value":-1082130432}},
 {{"f32":0.5,"key":"0x250c34ce","plug_type":9,"s32":0,"value":0}},
 {{"f32":0.0,"key":"0x12345678","plug_type":7,"s32":1,"value":1}},
 {{"f32":0.0,"key":"0xfdd8afd4","plug_type":3,"s32":1,"value":1}}]}}"#
        ))
        .unwrap()
    }

    fn pins(live: &Live, g: &Group, node: &str) -> Json {
        live.json(g, 0).get("nodes").and_then(|n| n.get(node)).and_then(|n| n.get("pins")).cloned().unwrap_or(Json::Null)
    }

    #[test]
    fn feat_a_group_knows_its_actor_nodes_wired_inputs_and_flag_nodes() {
        let g: Group = group();
        assert_eq!(g.actors.get(GORON), Some(&vec!["1".to_string(), "2/0".to_string()]));
        assert_eq!(g.actors.len(), 1);
        let wired: Vec<&String> = g.pins["1"].wired.iter().collect();
        assert_eq!(wired, vec!["IsForceArrived"]);
        assert_eq!(g.flags.get("5"), Some(&("GoronCity_BombHitsGoron006".to_string(), 0xd94b20d8)));
        assert_eq!(g.flags.len(), 1);
    }

    #[test]
    fn feat_pin_names_and_values_come_back_from_the_game_s_keys() {
        let got: BM<String, Json> = group().values("1", &reply(1, 9));
        let want: BM<String, Json> = BM::from([
            ("IsArrived".to_string(), Json::Bool(true)),
            ("IsForceArrived".to_string(), Json::Bool(true)),
            ("ActionType".to_string(), Json::Int(9)),
            ("SyncPlayASFrame".to_string(), Json::Num(-1.0)),
            ("PlayingASFrame".to_string(), Json::Num(0.5)),
        ]);
        assert_eq!(got, want);
    }

    #[test]
    fn feat_a_key_names_a_pin_only_on_its_own_side() {
        let g: Group = group();
        let r: Json = parse(r#"{"list":[{"f32":0.0,"key":"0xfdd8afd6","plug_type":0,"s32":1,"value":1}]}"#).unwrap();
        assert_eq!(g.values("1", &r), BM::new());
        assert_eq!(plug(3), None);
        assert_eq!(plug(0), Some((Side::In, Kind::Bool)));
        assert_eq!(plug(9), Some((Side::Out, Kind::Float)));
    }

    #[test]
    fn feat_a_change_is_logged_once_and_the_first_value_is_no_change() {
        let g: Group = group();
        let mut live: Live = Live::default();
        live.read(&g, GORON, "310.1", &reply(0, 9), 100);
        assert_eq!(live.json(&g, 0).get("changes"), Some(&Json::Arr(Vec::new())));
        live.read(&g, GORON, "310.1", &reply(1, 9), 200);
        live.read(&g, GORON, "310.1", &reply(1, 9), 300);
        let a: Json = live.json(&g, 0);
        let want: Json = parse(
            r#"[{"seq":1,"t":200,"node":"1","pin":"IsArrived","old":false,"new":true},
 {"seq":2,"t":200,"node":"2/0","pin":"IsArrived","old":false,"new":true}]"#,
        )
        .unwrap();
        assert_eq!(a.get("changes"), Some(&want));
        assert_eq!(a.get("seq"), Some(&Json::Int(2)));
        assert_eq!(live.json(&g, 2).get("changes"), Some(&Json::Arr(Vec::new())));
        assert_eq!(live.json(&g, 99).get("changes"), Some(&want));
        assert_eq!(a.get("nodes").and_then(|n| n.get("1")).and_then(|n| n.get("t")), Some(&Json::Int(300)));
    }

    #[test]
    fn feat_one_actor_gives_its_values_to_each_of_its_nodes() {
        let g: Group = group();
        let mut live: Live = Live::default();
        live.read(&g, GORON, "310.1", &reply(1, 9), 0);
        assert_eq!(pins(&live, &g, "2/0"), parse(r#"{"IsArrived":true}"#).unwrap());
        assert_eq!(pins(&live, &g, "1").get("ActionType"), Some(&Json::Int(9)));
        live.read(&g, "1", "1.1", &reply(1, 9), 0);
        assert_eq!(live.json(&g, 0).get("nodes").and_then(Json::as_obj).map(<[_]>::len), Some(2));
    }

    #[test]
    fn feat_a_new_actor_key_for_a_placement_starts_afresh() {
        let g: Group = group();
        let mut live: Live = Live::default();
        live.read(&g, GORON, "310.1", &reply(1, 9), 0);
        live.read(&g, GORON, "311.1", &reply(0, 12), 10);
        assert_eq!(live.json(&g, 0).get("seq"), Some(&Json::Int(0)));
        assert_eq!(pins(&live, &g, "1").get("ActionType"), Some(&Json::Int(12)));
        live.read(&g, GORON, "311.1", &reply(0, 9), 20);
        assert_eq!(live.json(&g, 0).get("seq"), Some(&Json::Int(1)));
    }

    #[test]
    fn feat_a_flag_node_shows_its_flag_and_logs_its_changes() {
        let g: Group = group();
        let mut live: Live = Live::default();
        live.flag(&g, 0xd94b20d8, &Json::Int(0), 5);
        live.flag(&g, 0x1, &Json::Int(1), 6);
        live.flag(&g, 0xd94b20d8, &Json::Int(1), 7);
        let a: Json = live.json(&g, 0);
        assert_eq!(a.get("nodes"), Some(&parse(r#"{"5":{"flag":"GoronCity_BombHitsGoron006","value":1,"t":7}}"#).unwrap()));
        assert_eq!(a.get("changes"), Some(&parse(r#"[{"seq":1,"t":7,"node":"5","pin":"value","old":0,"new":1}]"#).unwrap()));
    }

    #[test]
    fn feat_the_log_keeps_only_the_latest_changes() {
        let g: Group = group();
        let mut live: Live = Live::default();
        for i in 0..=KEPT as i64 + 1 {
            live.flag(&g, 0xd94b20d8, &Json::Int(i), i);
        }
        let a: Json = live.json(&g, 0);
        let ch: &[Json] = a.get("changes").and_then(Json::as_arr).unwrap_or(&[]);
        assert_eq!(ch.len(), KEPT);
        assert_eq!(ch.first().and_then(|c| c.get("seq")), Some(&Json::Int(2)));
    }

    fn list(rows: &[(&str, &str)]) -> Listed {
        let a: Vec<String> = rows.iter().map(|(k, p)| format!(r#"{{"key":"{k}","type":"Npc","placement":"{p}"}}"#)).collect();
        Listed::of(&parse(&format!(r#"{{"actors":[{{"key":"1.2","placement":null}},{}]}}"#, a.join(","))).unwrap())
    }

    #[test]
    fn feat_a_node_the_game_no_longer_has_leaves_and_comes_back_afresh() {
        let g: Group = group();
        let mut live: Live = Live::default();
        live.read(&g, GORON, "310.1", &reply(1, 9), 0);
        live.flag(&g, 0xd94b20d8, &Json::Int(0), 0);
        live.keep(&g, &BS::new());
        let a: Json = live.json(&g, 0);
        assert_eq!(a.get("nodes").and_then(Json::as_obj).map(<[_]>::len), Some(1));
        assert_eq!(a.get("seq"), Some(&Json::Int(0)));
        live.read(&g, GORON, "310.1", &reply(0, 12), 10);
        assert_eq!(live.json(&g, 0).get("seq"), Some(&Json::Int(0)));
        assert_eq!(pins(&live, &g, "1").get("ActionType"), Some(&Json::Int(12)));
        live.keep(&g, &BS::from([GORON.to_string()]));
        assert_eq!(pins(&live, &g, "1").get("ActionType"), Some(&Json::Int(12)));
    }

    #[test]
    fn feat_the_actor_list_s_placement_is_read_as_text() {
        let rec: Json = parse(r#"{"nodes":[{"id":"3","params":{},"ins":[],"outs":[],"actor":{"dec_hash":"16200660570320895454"}}],"wires":[]}"#).unwrap();
        let g: Group = Group::of(&rec);
        let mut rd: Reader = Reader::new("x");
        assert_eq!(rd.next(None, Inst::now()), Step::List);
        let r: Json = parse(r#"{"actors":[{"key":"4.1","placement":16200660570320895454},{"key":"6.1","placement":"123"},{"key":"5.1","placement":"16200660570320895454"}]}"#).unwrap();
        assert_eq!(rd.listed(&g, &Listed::of(&r), Inst::now()), BS::from(["16200660570320895454".to_string()]));
        assert_eq!(rd.next(None, Inst::now()), Step::Read("5.1".to_string(), "16200660570320895454".to_string()));
    }

    #[test]
    fn feat_one_actor_is_read_at_a_time_and_rounds_start_at_most_4_a_second() {
        let g: Group = group();
        let mut rd: Reader = Reader::new("x");
        let t0: Inst = Inst::now();
        assert_eq!(rd.next(Some("GoronCity_Child"), t0), Step::List);
        rd.listed(&g, &list(&[("310.1", GORON)]), t0);
        assert_eq!(rd.next(Some("GoronCity_Child"), t0), Step::Read("310.1".to_string(), GORON.to_string()));
        assert_eq!(rd.next(Some("GoronCity_Child"), t0 + Dur::from_millis(100)), Step::Wait);
        assert_eq!(rd.next(Some("GoronCity_Child"), t0 + ROUND), Step::Read("310.1".to_string(), GORON.to_string()));
    }

    #[test]
    fn feat_a_map_change_lists_the_actors_again() {
        let g: Group = group();
        let mut rd: Reader = Reader::new("x");
        let t0: Inst = Inst::now();
        rd.next(Some("GoronCity_Child"), t0);
        rd.listed(&g, &list(&[("310.1", GORON)]), t0);
        assert_eq!(rd.next(Some("Kakariko_Child"), t0 + ROUND), Step::List);
    }

    fn missed_twice(g: &Group, rd: &mut Reader) -> (bool, Step, bool) {
        let t0: Inst = Inst::now();
        rd.next(None, t0);
        rd.listed(g, &list(&[("310.1", GORON)]), t0);
        rd.next(None, t0);
        let first: bool = rd.missing("310.1", GORON);
        let then: Step = rd.next(None, t0);
        rd.listed(g, &list(&[("310.1", GORON)]), t0);
        rd.next(None, t0);
        (first, then, rd.missing("310.1", GORON))
    }

    #[test]
    fn feat_a_placement_not_found_is_listed_again_then_dropped() {
        let g: Group = group();
        let mut rd: Reader = Reader::new("x");
        assert_eq!(missed_twice(&g, &mut rd), (false, Step::List, true));
        assert_eq!(rd.next(None, Inst::now() + ROUND), Step::Wait);
        rd.found(GORON);
        assert_eq!(rd.listed(&g, &list(&[("311.1", GORON)]), Inst::now()).len(), 1);
        assert!(!rd.missing("311.1", GORON));
    }

    #[test]
    fn feat_a_dropped_actor_is_read_again_only_under_a_new_key() {
        let g: Group = group();
        let mut rd: Reader = Reader::new("x");
        missed_twice(&g, &mut rd);
        assert_eq!(rd.listed(&g, &list(&[("310.1", GORON)]), Inst::now()), BS::new());
        assert_eq!(rd.listed(&g, &list(&[("311.1", GORON)]), Inst::now()), BS::from([GORON.to_string()]));
    }

    fn two() -> Group {
        Group::of(
            &parse(
                r#"{"nodes":[{"id":"1","params":{},"ins":[],"outs":[],"actor":{"dec_hash":"11"}},
 {"id":"2","params":{},"ins":[],"outs":[],"actor":{"dec_hash":"22"}}],"wires":[]}"#,
            )
            .unwrap(),
        )
    }

    fn read(k: &str, p: &str) -> Step {
        Step::Read(k.to_string(), p.to_string())
    }

    #[test]
    fn feat_the_actors_are_listed_again_5_s_after_the_last_list() {
        let mut rd: Reader = Reader::new("x");
        let t0: Inst = Inst::now();
        rd.next(None, t0);
        rd.listed(&two(), &list(&[("1.1", "11")]), t0);
        assert_eq!(rd.next(None, t0 + RELIST - ROUND), read("1.1", "11"));
        assert_eq!(rd.next(None, t0 + RELIST), Step::List);
        rd.listed(&two(), &list(&[("1.1", "11"), ("2.1", "22")]), t0 + RELIST);
        assert_eq!(rd.next(None, t0 + RELIST), read("2.1", "22"));
    }

    #[test]
    fn feat_a_refused_list_keeps_the_rows_and_is_asked_again_only_5_s_later() {
        let mut rd: Reader = Reader::new("x");
        let t0: Inst = Inst::now();
        rd.next(None, t0);
        rd.listed(&two(), &list(&[("1.1", "11")]), t0);
        let t1: Inst = t0 + ROUND;
        rd.missing("1.1", "11");
        assert_eq!(rd.next(None, t1), Step::List);
        rd.refused(t1);
        assert_eq!(rd.next(None, t1 + ROUND), read("1.1", "11"));
        assert_eq!(rd.next(None, t1 + RELIST - ROUND), read("1.1", "11"));
        assert_eq!(rd.next(None, t1 + RELIST), Step::List);
        let mut first: Reader = Reader::new("y");
        assert_eq!(first.next(None, t0), Step::List);
        first.refused(t0);
        assert_eq!(first.next(None, t0 + RELIST - ROUND), Step::Wait);
        assert_eq!(first.next(None, t0 + RELIST), Step::List);
    }

    #[test]
    fn feat_a_new_list_keeps_the_round_and_the_place_in_it() {
        let mut rd: Reader = Reader::new("x");
        let t0: Inst = Inst::now();
        rd.next(None, t0);
        rd.listed(&two(), &list(&[("1.1", "11"), ("2.1", "22")]), t0);
        assert_eq!(rd.next(None, t0), read("1.1", "11"));
        rd.missing("2.1", "22");
        assert_eq!(rd.next(None, t0), Step::List);
        rd.listed(&two(), &list(&[("1.1", "11"), ("2.1", "22")]), t0);
        assert_eq!(rd.next(None, t0), read("2.1", "22"));
        assert_eq!(rd.next(None, t0 + ROUND / 2), Step::Wait);
        assert_eq!(rd.next(None, t0 + ROUND), read("1.1", "11"));
    }

    #[test]
    fn feat_a_new_list_with_the_same_keys_keeps_the_values_and_logs_nothing() {
        let g: Group = group();
        let mut live: Live = Live::default();
        live.read(&g, GORON, "310.1", &reply(1, 9), 0);
        live.keep(&g, &BS::from([GORON.to_string()]));
        live.read(&g, GORON, "310.1", &reply(1, 9), 10);
        assert_eq!(live.json(&g, 0).get("seq"), Some(&Json::Int(0)));
        assert_eq!(pins(&live, &g, "1").get("ActionType"), Some(&Json::Int(9)));
    }

    #[test]
    fn feat_the_flag_nodes_are_asked_for_by_hash_once_each() {
        let rec: Json = parse(
            r#"{"nodes":[{"id":"5","params":{"GameDataNameBool":"GoronCity_BombHitsGoron006"},"ins":[],"outs":[]},
 {"id":"7","params":{"GameDataNameBool":"GoronCity_BombHitsGoron006"},"ins":[],"outs":[]}],"wires":[]}"#,
        )
        .unwrap();
        assert_eq!(Group::of(&rec).hexes(), vec!["0xd94b20d8".to_string()]);
    }

    fn made(rows: &[(&str, &str, &str)]) -> Group {
        let n: Vec<String> = rows.iter().map(|(id, p, gy)| format!(r#"{{"id":"{id}","params":{{}},"ins":[],"outs":[],"actor":{{"gyaml":"{gy}","dec_hash":"{p}"}}}}"#)).collect();
        Group::of(&parse(&format!(r#"{{"nodes":[{},{{"id":"9","params":{{"GameDataNameBool":"GoronCity_BombHitsGoron006"}},"ins":[],"outs":[]}}],"wires":[]}}"#, n.join(","))).unwrap())
    }

    fn seen(rows: &[(&str, Option<f64>)], capped: bool) -> Listed {
        let mut a: Vec<String> = rows.iter().map(|(p, d)| format!(r#"{{"key":"{p}.1","placement":"{p}","distance":{}}}"#, d.map_or("null".to_string(), |d| d.to_string()))).collect();
        a.push(r#"{"key":"1.2","placement":null,"distance":0.5}"#.to_string());
        Listed::of(&parse(&format!(r#"{{"capped":{capped},"actors":[{}]}}"#, a.join(","))).unwrap())
    }

    fn keys(v: &[Json]) -> Vec<&str> {
        v.iter().filter_map(|j| j.get("key").and_then(Json::as_str)).collect()
    }

    #[test]
    fn feat_a_group_is_in_use_with_one_loaded_actor_and_out_with_none() {
        let groups: Groups = vec![("in".to_string(), made(&[("1", "11", "Npc_A"), ("2", "12", "Npc_B")])), ("out".to_string(), made(&[("1", "21", "Npc_C")]))];
        let got: Vec<Json> = active(&groups, &seen(&[("12", Some(3.0)), ("12", Some(2.5))], true), &HM::new());
        assert_eq!(got, vec![parse(r#"{"key":"in","actor":"Npc_B","loaded":1,"of":2,"distance":2.5,"changed":null}"#).unwrap()]);
        assert!(seen(&[], true).capped && !seen(&[], false).capped);
    }

    #[test]
    fn feat_active_groups_come_nearest_first_then_by_key_with_no_distance_last() {
        let g = |p: &str| made(&[("1", p, "Npc_A")]);
        let groups: Groups = vec![("d".to_string(), g("4")), ("c".to_string(), g("3")), ("b".to_string(), g("2")), ("a".to_string(), g("1"))];
        let got: Vec<Json> = active(&groups, &seen(&[("1", None), ("2", Some(9.0)), ("3", Some(1.0)), ("4", Some(9.0))], false), &HM::new());
        assert_eq!(keys(&got), ["c", "b", "d", "a"]);
        assert_eq!(got[3].get("distance"), Some(&Json::Null));
    }

    #[test]
    fn feat_a_group_is_named_by_its_nearest_actor_that_is_not_an_event_proxy() {
        let groups: Groups = vec![("g".to_string(), made(&[("1", "1", PROXY), ("2", "2", "Npc_Far"), ("3", "3", "Npc_Gone")]))];
        let got: Vec<Json> = active(&groups, &seen(&[("1", Some(1.0)), ("2", Some(8.0))], false), &HM::new());
        assert_eq!(got[0].get("actor").and_then(Json::as_str), Some("Npc_Far"));
        let only: Groups = vec![("g".to_string(), made(&[("1", "1", PROXY)]))];
        assert_eq!(active(&only, &seen(&[("1", Some(1.0))], false), &HM::new())[0].get("actor").and_then(Json::as_str), Some(PROXY));
    }

    #[test]
    fn feat_changed_is_the_last_change_of_a_flag_the_group_names() {
        let groups: Groups = vec![("g".to_string(), made(&[("1", "1", "Npc_A")]))];
        let changed: HM<u32, i64> = HM::from([(0xd94b20d8, 1700), (0x1, 9999)]);
        assert_eq!(active(&groups, &seen(&[("1", Some(1.0))], false), &changed)[0].get("changed"), Some(&Json::Int(1700)));
    }
}
