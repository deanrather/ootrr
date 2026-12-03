use crate::error::{Error, Res};
use crate::json::{self, Json};

pub const CATALOG: &str = include_str!("../../../../data/enemy_gates.json");
pub const RULES: &str = include_str!("../../../../data/enemy_gate_rules.json");
pub const FORMAT: i64 = 1;
pub const NOTE: &str = "Identifiers only, written by the test difficulty::gate_scan::tests::the_shipped_gate_catalog_matches_the_game. One row per map logic group that names a fighting enemy and something it drives. mech: counter = the group holds an enemy counter, typed = an enemy sits on a node class of its own kind, simple = generic nodes only, other = none of these. counted: the counter links to the enemy. options: the kinds the Enemy randomizer may put there (floor, size, map and medium rules of the Any kind option, from the navigation mesh). all_kinds: the same under the All kinds choice, whose map rule also opens the maps in swap::SWAP_ONLY and whose timed rooms take only sword-beatable kinds; written only where it differs from options. name: the placed name of an enemy that an event flow or a logic module reads by name (the lists in swap_refs); written only for those, and the kill-room plan never changes them. reads and safe: written wherever the enemy stands on a node of the module, whatever its class. reads = the outputs of that node the room module reads, from the module file; safe = it reads nothing but Dead and Logic_Alive, or IsDeadNotDelay only through an OperateOR that also takes the same node's Dead, so another kind bound to the node opens the room the same way (difficulty::gate_reads). every_kind: the kinds of the enemy data's bag outside the kill table that fit the spot by the enemy data and pass the spot rules Every enemy uses elsewhere (difficulty::swap_wide, swap_any::wide_why); the kill-room plan applies its own room and logic rules on top; written only where there is one.";
pub const COUNTER: &str = "counter";
pub const ALL_KEY: &str = "all_kinds";
pub const NAME_KEY: &str = "name";
pub const READS_KEY: &str = "reads";
pub const SAFE_KEY: &str = "safe";
pub const WIDE_KEY: &str = "every_kind";
pub const BOTH: &str = "counter+typed";
pub const TYPED_MECH: &str = "typed";

#[derive(Clone, Debug, PartialEq)]
pub struct Foe {
    pub hash: u64,
    pub kind: String,
    pub counted: bool,
    pub node: String,
    pub name: String,
    pub options: Vec<String>,
    pub all: Vec<String>,
    pub reads: Vec<String>,
    pub safe: bool,
    pub wide: Vec<String>,
}

impl Foe {
    pub fn kinds(&self, all: bool) -> &[String] {
        if all { &self.all } else { &self.options }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gate {
    pub id: String,
    pub map: String,
    pub room: Option<i32>,
    pub mech: String,
    pub boss: bool,
    pub locking: bool,
    pub drives: Vec<String>,
    pub chests: Vec<String>,
    pub foes: Vec<Foe>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub id: String,
    pub swap: bool,
    pub locations: Vec<String>,
    pub exits: Vec<(String, String)>,
    pub entries: Vec<(String, String)>,
    pub evidence: String,
}

fn bad(what: &str) -> Error {
    Error::Msg(format!("enemy gates: {what}"))
}

fn text(j: &Json, k: &str) -> Res<String> {
    j.get(k).and_then(|x| x.as_str()).map(|s| s.to_string()).ok_or_else(|| bad(&format!("{k} is missing")))
}

fn flag(j: &Json, k: &str) -> Res<bool> {
    j.get(k).and_then(|x| x.as_bool()).ok_or_else(|| bad(&format!("{k} is missing")))
}

fn texts(j: &Json, k: &str) -> Res<Vec<String>> {
    let a: &[Json] = j.get(k).and_then(|x| x.as_arr()).ok_or_else(|| bad(&format!("{k} is missing")))?;
    a.iter().map(|x| x.as_str().map(|s| s.to_string()).ok_or_else(|| bad(&format!("{k} holds something that is not text")))).collect()
}

fn pairs(j: &Json, k: &str) -> Res<Vec<(String, String)>> {
    let a: &[Json] = j.get(k).and_then(|x| x.as_arr()).ok_or_else(|| bad(&format!("{k} is missing")))?;
    let mut out: Vec<(String, String)> = Vec::new();
    for x in a {
        match x.as_arr() {
            Some([f, t]) => out.push((f.as_str().ok_or_else(|| bad("an exit name is not text"))?.to_string(), t.as_str().ok_or_else(|| bad("an exit name is not text"))?.to_string())),
            _ => return Err(bad(&format!("{k} needs [from, to] pairs"))),
        }
    }
    Ok(out)
}

pub fn to_json(gates: &[Gate]) -> Json {
    let rows: Vec<Json> = gates
        .iter()
        .map(|g| {
            let foes: Vec<Json> = g
                .foes
                .iter()
                .map(|f| {
                    let j: Json = Json::obj().with("hash", Json::from(format!("{:016x}", f.hash).as_str())).with("kind", Json::from(f.kind.as_str())).with("counted", Json::Bool(f.counted)).with("node", Json::from(f.node.as_str())).with("options", Json::strs(f.options.iter().map(|s| s.as_str())));
                    let j: Json = if f.name.is_empty() { j } else { j.with(NAME_KEY, Json::from(f.name.as_str())) };
                    let j: Json = if f.node != crate::difficulty::gate_scan::NO_NODE { j.with(READS_KEY, Json::strs(f.reads.iter().map(|s| s.as_str()))).with(SAFE_KEY, Json::Bool(f.safe)) } else { j };
                    let j: Json = if f.all == f.options { j } else { j.with(ALL_KEY, Json::strs(f.all.iter().map(|s| s.as_str()))) };
                    if f.wide.is_empty() { j } else { j.with(WIDE_KEY, Json::strs(f.wide.iter().map(|s| s.as_str()))) }
                })
                .collect();
            Json::obj()
                .with("id", Json::from(g.id.as_str()))
                .with("map", Json::from(g.map.as_str()))
                .with("room", g.room.map(|r| Json::Int(r as i64)).unwrap_or(Json::Null))
                .with("mech", Json::from(g.mech.as_str()))
                .with("boss", Json::Bool(g.boss))
                .with("locking", Json::Bool(g.locking))
                .with("drives", Json::strs(g.drives.iter().map(|s| s.as_str())))
                .with("chests", Json::strs(g.chests.iter().map(|s| s.as_str())))
                .with("foes", Json::Arr(foes))
        })
        .collect();
    Json::obj().with("format", Json::Int(FORMAT)).with("note", Json::from(NOTE)).with("gates", Json::Arr(rows))
}

pub fn from_json(j: &Json) -> Res<Vec<Gate>> {
    if j.get("format").and_then(|x| x.as_i64()) != Some(FORMAT) {
        return Err(bad("the catalog has another format"));
    }
    let mut out: Vec<Gate> = Vec::new();
    for g in j.get("gates").and_then(|x| x.as_arr()).ok_or_else(|| bad("gates is missing"))? {
        let mut foes: Vec<Foe> = Vec::new();
        for f in g.get("foes").and_then(|x| x.as_arr()).ok_or_else(|| bad("foes is missing"))? {
            let hash: u64 = u64::from_str_radix(&text(f, "hash")?, 16).map_err(|_| bad("a hash is not hex"))?;
            let options: Vec<String> = texts(f, "options")?;
            let all: Vec<String> = if f.get(ALL_KEY).is_some() { texts(f, ALL_KEY)? } else { options.clone() };
            let name: String = if f.get(NAME_KEY).is_some() { text(f, NAME_KEY)? } else { String::new() };
            let reads: Vec<String> = if f.get(READS_KEY).is_some() { texts(f, READS_KEY)? } else { Vec::new() };
            let safe: bool = if f.get(SAFE_KEY).is_some() { flag(f, SAFE_KEY)? } else { false };
            let wide: Vec<String> = if f.get(WIDE_KEY).is_some() { texts(f, WIDE_KEY)? } else { Vec::new() };
            foes.push(Foe { hash, kind: text(f, "kind")?, counted: flag(f, "counted")?, node: text(f, "node")?, name, options, all, reads, safe, wide });
        }
        let room: Option<i32> = g.get("room").and_then(|x| x.as_i64()).map(|r| r as i32);
        out.push(Gate { id: text(g, "id")?, map: text(g, "map")?, room, mech: text(g, "mech")?, boss: flag(g, "boss")?, locking: flag(g, "locking")?, drives: texts(g, "drives")?, chests: texts(g, "chests")?, foes });
    }
    Ok(out)
}

pub fn catalog() -> Res<Vec<Gate>> {
    from_json(&json::parse(CATALOG)?)
}

pub fn rules_from(j: &Json) -> Res<Vec<Rule>> {
    let mut out: Vec<Rule> = Vec::new();
    for r in j.get("rules").and_then(|x| x.as_arr()).ok_or_else(|| bad("rules is missing"))? {
        out.push(Rule { id: text(r, "id")?, swap: flag(r, "swap")?, locations: texts(r, "locations")?, exits: pairs(r, "exits")?, entries: pairs(r, "entries")?, evidence: text(r, "evidence")? });
    }
    Ok(out)
}

pub fn rules() -> Res<Vec<Rule>> {
    rules_from(&json::parse(RULES)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_catalog_survives_the_round_trip() {
        let g: Gate = Gate {
            id: "Map/Module".to_string(),
            map: "Map".to_string(),
            room: Some(4),
            mech: COUNTER.to_string(),
            boss: false,
            locking: true,
            drives: vec!["Obj_TBox".to_string()],
            chests: vec!["A Chest".to_string()],
            foes: vec![Foe { hash: 0xd43b_6499_9c27_2d7c, kind: "Enemy_Floormaster".to_string(), counted: true, node: "ActorLogicSimpleActor".to_string(), name: "Floormaster01InsideGanonCastle17".to_string(), options: vec!["Enemy_Wolfos".to_string()], all: vec!["Enemy_Wolfos".to_string(), "Enemy_ReDead".to_string()], reads: Vec::new(), safe: false, wide: vec!["Enemy_Guay_Fixed".to_string()] }],
        };
        let open: Gate = Gate { room: None, ..g.clone() };
        let j: Json = to_json(&[g.clone(), open.clone()]);
        let back: Vec<Gate> = from_json(&json::parse(&j.pretty()).unwrap()).unwrap();
        assert_eq!(back, vec![g, open]);
    }

    #[test]
    fn the_shipped_files_parse_and_every_rule_names_a_catalog_gate() {
        let gates: Vec<Gate> = catalog().unwrap();
        let rs: Vec<Rule> = rules().unwrap();
        assert!(gates.len() > 100, "{}", gates.len());
        for r in &rs {
            assert_eq!(gates.iter().filter(|g| g.id == r.id).count(), 1, "{}", r.id);
            assert_eq!(rs.iter().filter(|x| x.id == r.id).count(), 1, "{}", r.id);
            assert!(!r.evidence.is_empty(), "{}", r.id);
        }
    }

    #[test]
    fn every_baked_every_kind_stands_where_its_kill_room_foe_stands() {
        use crate::difficulty::enemy_data as ed;
        let d: &ed::Data = ed::data().unwrap();
        let (mut pairs, mut foes): (usize, usize) = (0, 0);
        for g in catalog().unwrap() {
            for f in g.foes.iter().filter(|f| !f.wide.is_empty()) {
                let at: Vec<&ed::Placement> = d.placements.iter().filter(|p| p.hash == Some(f.hash) && p.scope != ed::Scope::DreamWorld).collect();
                assert!(!at.is_empty(), "{} {:016x}", g.id, f.hash);
                for k in &f.wide {
                    let kind: &ed::Kind = d.kind(k).unwrap_or_else(|| panic!("{k}: no kind"));
                    for p in &at {
                        assert!(ed::stands_in(kind, p).is_ok(), "{} {:016x} -> {k}: {:?}", g.id, f.hash, ed::stands_in(kind, p));
                    }
                    pairs += 1;
                }
                foes += 1;
            }
        }
        println!("{foes} kill-room foes, {pairs} baked every_kind pairs stand");
        assert!(pairs > 0);
    }
}
