use crate::error::{Error, Res};
use crate::json::{self, Json};

pub const RULES: &str = include_str!("../../../../data/enemy_gate_rules.json");
pub const SCAN: &str = "scan";
pub const COUNTER: &str = "counter";
pub const ALL_KEY: &str = "all_kinds";
pub const NAME_KEY: &str = "name";
pub const READS_KEY: &str = "reads";
pub const SAFE_KEY: &str = "safe";
pub const WIDE_KEY: &str = "every_kind";
pub const BOTH: &str = "counter+typed";
pub const TYPED_MECH: &str = "typed";
pub const NOT_READ: &str = "not a gate: nothing reads these enemies' deaths";
pub const FLAG_ONLY: &str = "not a gate: the kill only sets a flag that nothing is seen to read";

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

fn scan_json(g: &Gate) -> Json {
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
        .with("map", Json::from(g.map.as_str()))
        .with("room", g.room.map(|r| Json::Int(r as i64)).unwrap_or(Json::Null))
        .with("mech", Json::from(g.mech.as_str()))
        .with("boss", Json::Bool(g.boss))
        .with("locking", Json::Bool(g.locking))
        .with("drives", Json::strs(g.drives.iter().map(|s| s.as_str())))
        .with("chests", Json::strs(g.chests.iter().map(|s| s.as_str())))
        .with("foes", Json::Arr(foes))
}

pub fn to_json(gates: &[Gate], base: &Json) -> Res<Json> {
    let recs: &[(String, Json)] = base.as_obj().ok_or_else(|| bad("the gates file is not an object"))?;
    if let Some(g) = gates.iter().find(|g| !recs.iter().any(|r| r.0 == g.id)) {
        return Err(bad(&format!("{} has no record in data/gates.json: add one with its hand-kept facts first", g.id)));
    }
    let mut out: Vec<(String, Json)> = Vec::new();
    for (id, rec) in recs {
        let fields: &[(String, Json)] = rec.as_obj().ok_or_else(|| bad(&format!("{id} is not an object")))?;
        let mut r: Json = Json::Obj(fields.iter().filter(|e| e.0 != SCAN).cloned().collect());
        if let Some(g) = gates.iter().find(|g| g.id == *id) {
            r.put(SCAN, scan_json(g));
        }
        out.push((id.clone(), r));
    }
    Ok(Json::Obj(out))
}

pub fn file_text(j: &Json) -> String {
    let lines: Vec<String> = j.pretty().lines().map(|l| format!("{}{}", " ".repeat((l.len() - l.trim_start_matches(' ').len()) / 2), l.trim_start_matches(' '))).collect();
    lines.join("\n") + "\n"
}

pub fn from_json(j: &Json) -> Res<Vec<Gate>> {
    let mut out: Vec<Gate> = Vec::new();
    for (id, rec) in j.as_obj().ok_or_else(|| bad("the gates file is not an object"))? {
        let Some(g) = rec.get(SCAN) else {
            continue;
        };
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
        out.push(Gate { id: id.clone(), map: text(g, "map")?, room, mech: text(g, "mech")?, boss: flag(g, "boss")?, locking: flag(g, "locking")?, drives: texts(g, "drives")?, chests: texts(g, "chests")?, foes });
    }
    Ok(out)
}

pub fn scanned() -> Res<Vec<Gate>> {
    from_json(&json::parse(crate::difficulty::enemy_data::GATES)?)
}

pub fn catalog() -> Res<Vec<Gate>> {
    let d: &crate::difficulty::enemy_data::Data = crate::difficulty::enemy_data::data()?;
    Ok(scanned()?.into_iter().filter(|g| d.is_gate(&g.id)).collect())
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
        let open: Gate = Gate { id: "Map/Other".to_string(), room: None, ..g.clone() };
        let hand: Json = Json::obj().with("map", Json::from("Dream")).with("opens", Json::Null);
        let base: Json = Json::obj().with("Map/Module", hand.clone().with(SCAN, Json::Null)).with("Map/Other", hand.clone()).with("Map/Quiet", hand.clone());
        let j: Json = to_json(&[g.clone(), open.clone()], &base).unwrap();
        let back: Vec<Gate> = from_json(&json::parse(&file_text(&j)).unwrap()).unwrap();
        assert_eq!(back, vec![g, open]);
        assert_eq!(j.get("Map/Quiet"), Some(&hand));
        assert_eq!(j.get("Map/Module").and_then(|r| r.get("map")), hand.get("map"));
        assert_eq!(j.as_obj().map(|o| o.iter().map(|e| e.0.as_str()).collect::<Vec<&str>>()), Some(vec!["Map/Module", "Map/Other", "Map/Quiet"]));
        let stray: Gate = Gate { id: "Map/None".to_string(), ..back[0].clone() };
        assert!(to_json(&[stray], &base).unwrap_err().to_string().contains("Map/None has no record"));
        assert!(file_text(&Json::obj().with("a", Json::Arr(vec![Json::Int(1)]))).starts_with("{\n \"a\": [\n  1\n ]\n}\n"));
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
    fn a_group_whose_enemies_nothing_reads_is_no_gate_and_its_enemies_are_ordinary() {
        use crate::difficulty::enemy_data as ed;
        let d: &ed::Data = ed::data().unwrap();
        let all: Vec<Gate> = scanned().unwrap();
        let live: Vec<Gate> = catalog().unwrap();
        let freed: Vec<&ed::Gate> = d.gates.values().filter(|g| g.not_a_gate_reason.as_deref().is_some_and(|r| r.starts_with(NOT_READ))).collect();
        let waited: std::collections::HashSet<u64> = crate::difficulty::swap_refs::waited(&live);
        let w: crate::difficulty::swap_wide::Wide = crate::difficulty::swap_wide::Wide::plan().unwrap();
        let (mut foes, mut open, mut swappable): (usize, usize, usize) = (0, 0, 0);
        for g in &freed {
            assert!(!g.is_gate && all.iter().any(|x| x.id == g.id) && !live.iter().any(|x| x.id == g.id), "{}", g.id);
            for m in &g.watches {
                let h: u64 = d.placement(&m.placement).and_then(|p| p.hash).unwrap();
                assert!(!waited.contains(&h), "{} {h:016x}", g.id);
                foes += 1;
                open += usize::from(w.open(h).is_some());
                swappable += usize::from(d.keep(h).is_none());
            }
        }
        println!("NOT READ {} groups, {foes} enemies: {open} open to the ordinary draw, {swappable} not kept by their own placement", freed.len());
        assert_eq!(freed.len(), 22);
        assert_eq!(open, foes);
        assert!(swappable + 2 >= foes, "{swappable} of {foes}");
        let ganon: &ed::Gate = d.gate("InsideGanonCastle/InsideGanonCastle_Level_Room_17_Prefab_396d").unwrap();
        assert!(!ganon.is_gate && ganon.not_a_gate_reason.as_deref().is_some_and(|r| r.contains("Defeat_Ganon")));
    }

    #[test]
    fn a_group_whose_kill_only_sets_a_flag_nothing_reads_is_no_gate_and_its_enemies_are_ordinary() {
        use crate::difficulty::enemy_data as ed;
        let d: &ed::Data = ed::data().unwrap();
        let live: Vec<Gate> = catalog().unwrap();
        let flagged: Vec<&ed::Gate> = d.gates.values().filter(|g| g.not_a_gate_reason.as_deref() == Some(FLAG_ONLY)).collect();
        let w: crate::difficulty::swap_wide::Wide = crate::difficulty::swap_wide::Wide::plan().unwrap();
        let (mut foes, mut open, mut swappable): (usize, usize, usize) = (0, 0, 0);
        for g in &flagged {
            assert!(!g.is_gate && g.guards_can_be_swapped && !live.iter().any(|x| x.id == g.id), "{}", g.id);
            for m in &g.watches {
                let h: u64 = d.placement(&m.placement).and_then(|p| p.hash).unwrap();
                foes += 1;
                open += usize::from(w.open(h).is_some());
                swappable += usize::from(d.keep(h).is_none());
            }
        }
        println!("FLAG ONLY {} groups, {foes} enemies: {open} open to the ordinary draw, {swappable} not kept by their own placement", flagged.len());
        let ids: Vec<&str> = flagged.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["ForestTemple/ForestTemple_Level_Room_21_Prefab_eac1", "WaterTemple/WaterTemple_Level_Room_02_Prefab_b51d", "WaterTemple/WaterTemple_Level_Room_06_Prefab_4b17", "WaterTemple/WaterTemple_Level_Room_10_Prefab_5812", "WaterTemple/WaterTemple_Level_Room_15_Prefab_692d"]);
        assert_eq!((open, swappable), (foes, foes));
    }

    #[test]
    fn a_gate_record_names_the_map_room_its_watched_enemies_stand_in() {
        use crate::difficulty::enemy_data as ed;
        let d: &ed::Data = ed::data().unwrap();
        let all: Vec<Gate> = scanned().unwrap();
        let mut checked: usize = 0;
        let mut bad: Vec<String> = Vec::new();
        for g in d.gates.values() {
            let scan: Option<i32> = all.iter().find(|s| s.id == g.id).and_then(|s| s.room);
            for m in &g.watches {
                let Some(p) = d.placement(&m.placement) else {
                    continue;
                };
                if p.room.is_none() {
                    continue;
                }
                checked += 1;
                if p.room != g.room || p.room != scan.map(i64::from) {
                    bad.push(format!("{}: placement {:?}, record {:?}, scan {:?}", g.id, p.room, g.room, scan));
                }
            }
        }
        println!("{checked} watched placements checked");
        assert!(bad.is_empty(), "{bad:#?}");
        assert_eq!(d.gate("ForestTemple/ForestTemple_Level_Room_18_Prefab_d8e6").unwrap().room, Some(22));
    }

    #[test]
    fn the_copy_kinds_are_baked_like_the_kinds_the_build_draws() {
        let all: Vec<Gate> = scanned().unwrap();
        let has = |k: &str| -> bool { all.iter().any(|g| g.foes.iter().any(|f| f.wide.iter().any(|w| w == k))) };
        for k in ["Enemy_IronKnuckle_Silver_Awake", "Enemy_IronKnuckle_Black_Awake", "Enemy_IronKnuckle_White_Awake", "Enemy_Gerudo_Fighter"] {
            assert!(has(k), "{k} is drawn by Wide::built but baked into no foe's every_kind");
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
