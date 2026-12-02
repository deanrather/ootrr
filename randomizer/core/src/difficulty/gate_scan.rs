use std::collections::BTreeMap;
use std::collections::HashMap as Map;
use std::collections::HashSet as Set;

use crate::ainb::Ainb;
use crate::byml::{Byml, Node};
use crate::difficulty::extras::{files, gyaml, pos, room, tally, EXT};
use crate::difficulty::gate_data::{Foe, Gate, COUNTER};
use crate::difficulty::gate_kills;
use crate::difficulty::ground::{self, Ground};
use crate::difficulty::horde::{self, lift_of, Class, Kind};
use crate::difficulty::swap::{self, Guard, Pool};
use crate::difficulty::swap_any::{self, Fit, Site};
use crate::difficulty::swap_fit::{self, Spot, Table};
use crate::difficulty::swap_refs;
use crate::difficulty::swap_why;
use crate::difficulty::tektites;
use crate::error::{Error, Res};
use crate::json::{self, Json};
use crate::placement::hash_of;
use crate::romfs::Romfs;

pub const NOT_FOES: &[&str] = &["Gold", "Scrub", "_Dictionary", "Haribote", "Attention", "Manager", "Performer", "_Leaf"];
pub const DRIVES: &[&str] = &["Shutter", "TBox", "EnemyCounter", "Lock", "Key", "Switch", "Lift", "Web", "Crack", "Wall", "Door", "Bars", "EventRequest", "Elevator", "Block", "Platform", "Ladder", "Torch", "Kakushi", "Hookshot", "HookShot", "Target", "Bridge", "Gate"];
pub const BOSSES: &[&str] = &["DungeonBoss", "MiddleBoss"];
pub const COUNTER_ACTOR: &str = "Obj_EnemyCounter";
pub const CHEST: &str = "Obj_TBox";
pub const LOGIC_DIR: &str = "Logic";
pub const NAME_PROP: &str = "InstanceName";
pub const TYPED: &str = "ActorLogicEnemy";
pub const SIMPLE: &str = "ActorLogicSimple";
pub const NO_NODE: &str = "none";
pub const FLOOR_UP: f32 = 1.0;
pub const FLOOR_DROP: f32 = 8.0;
pub const STAND_INS: &[(&str, Class, f32)] = &[("Enemy_Stinger", Class::Fly, 1.0), ("Enemy_Freezard_Fixed", Class::Flat, 0.0), ("Enemy_Floormaster_Truth", Class::Flat, 0.0), ("Enemy_Beamos", Class::Flat, 0.0)];

#[derive(Clone, Debug, Default)]
pub struct Maps {
    pub seen: Map<u64, u32>,
    pub all: BTreeMap<&'static str, Vec<(String, Node)>>,
    pub acts: BTreeMap<String, Vec<Node>>,
    pub groups: BTreeMap<String, Vec<Node>>,
    pub files: BTreeMap<String, Vec<String>>,
}

pub struct Place<'a> {
    pub map: &'a str,
    pub pool: Pool,
    pub guard: Guard,
    pub site: Site<'a>,
    pub knights: bool,
    pub table: Option<&'a Table>,
}

pub fn foe(g: &str) -> bool {
    g.starts_with("Enemy_") && !NOT_FOES.iter().any(|s| g.contains(s))
}

pub fn maps(rf: &mut Romfs) -> Res<Maps> {
    let mut m: Maps = Maps::default();
    for f in files(rf)? {
        let y: Byml = rf.read_byml(&f)?;
        tally(&y.root, &mut m.seen);
        let Some(map) = horde::map_of(&f).filter(|_| f.ends_with(EXT)) else {
            continue;
        };
        m.acts.entry(map.clone()).or_default().extend(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().cloned());
        m.groups.entry(map.clone()).or_default().extend(y.root.get("AiGroups").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().cloned());
        m.files.entry(map).or_default().push(f);
    }
    let every: Vec<Node> = m.acts.values().flatten().cloned().collect();
    m.all = swap::loose(swap::donors_with(&every, &m.seen, &pick));
    for k in gate_kills::MINIS {
        m.all.entry(k).or_default();
    }
    Ok(m)
}

pub fn place<'a>(m: &Maps, map: &'a str, floor: Option<&'a Ground>) -> Place<'a> {
    let acts: &[Node] = m.acts.get(map).map(|v| v.as_slice()).unwrap_or(&[]);
    let knights: bool = acts.iter().any(|a| gyaml(a).starts_with(horde::KNIGHT_PREFIX));
    Place { map, pool: Pool { here: swap::donors_with(acts, &m.seen, &pick), all: m.all.clone() }, guard: swap::guard(map, acts, &m.seen), site: swap_any::site(acts, floor), knights, table: None }
}

fn pick(g: &str) -> Option<&'static str> {
    target(g).map(|k| k.gyaml)
}

pub fn target(g: &str) -> Option<Kind> {
    if let Some(k) = swap::class(g) {
        return Some(*k);
    }
    if gate_kills::mini(g) {
        return horde::kind(g).copied();
    }
    gate_kills::of(g).filter(|k| gate_kills::needs_items(k)).and_then(|k| source(k.gyaml))
}

pub fn source(g: &str) -> Option<Kind> {
    if let Some(k) = horde::kind(g) {
        let class: Class = if k.class == Class::Mini { Class::Flat } else { k.class };
        return Some(Kind { class, ..*k });
    }
    STAND_INS.iter().find(|s| s.0 == g).map(|s| Kind { gyaml: s.0, class: s.1, fun: 0, lift: s.2, group: 0, away: false })
}

impl Place<'_> {
    pub fn allowed(&self, to: &Kind) -> bool {
        let knight: bool = to.gyaml.starts_with(horde::KNIGHT_PREFIX);
        !(knight && self.knights)
    }

    pub fn fit(&self, a: &Node, to: &Kind) -> Option<Fit> {
        self.fit_as(a, to, false)
    }

    pub fn fit_as(&self, a: &Node, to: &Kind, all: bool) -> Option<Fit> {
        let from: Kind = source(gyaml(a))?;
        let walk: Kind = if to.class == Class::Mini { Kind { class: Class::Flat, ..*to } } else { *to };
        let g: &Guard = &self.guard;
        let family: bool = gyaml(a).starts_with(to.gyaml) || to.gyaml.starts_with(gyaml(a));
        let barred: bool = if g.dungeon { room(a).is_none_or(|r| g.banned.contains(&r)) } else { g.barred(a) };
        let ok: bool = !family
            && !barred
            && swap_why::map_as(self.map, all).is_none()
            && !(g.timed(a) && !gate_kills::blade(to.gyaml))
            && !(all && self.measured(a).is_some_and(|(t, s)| t.why(tektites::plain(to.gyaml), s).is_err()))
            && !swap::NO_TARGET.contains(&to.gyaml)
            && !swap::kept(self.map, to.gyaml)
            && self.allowed(to)
            && swap::fits(self.map, &walk, g)
            && (!horde::percher(to.gyaml) || horde::percher(from.gyaml))
            && (!matches!(to.class, Class::Water | Class::Sand | Class::Ceiling) || to.class == from.class)
            && (to.gyaml != swap_any::LIKE_LIKE || !swap_any::TUNIC_MAPS.iter().any(|m| self.map.starts_with(m)))
            && self.pool.shape(to.gyaml).is_some();
        if !ok {
            return None;
        }
        let f: Fit = self.site.fit(a, &from, &walk, g.dungeon, &[])?;
        let (y, face): (f32, u32) = self.floor(a, &from)?;
        let p: [f32; 3] = pos(a)?;
        if to.class != Class::Fly && !self.site.stands([p[0], y, p[2]], face, to) {
            return None;
        }
        Some(Fit { y: Some(y + lift_of(to, g.dungeon)), big: f.big })
    }

    pub fn measured(&self, a: &Node) -> Option<(&Table, &Spot)> {
        let t: &Table = self.table?;
        t.measured(self.map, hash_of(a)?).map(|s| (t, s))
    }

    pub fn floor(&self, a: &Node, from: &Kind) -> Option<(f32, u32)> {
        let p: [f32; 3] = pos(a)?;
        self.site.ground?.floor_near(p[0], p[1] - lift_of(from, self.guard.dungeon), p[2], FLOOR_UP, FLOOR_DROP)
    }

    pub fn options(&self, a: &Node) -> Vec<String> {
        self.options_as(a, false)
    }

    pub fn options_as(&self, a: &Node, all: bool) -> Vec<String> {
        gate_kills::pool().into_iter().filter_map(target).filter(|o| self.fit_as(a, o, all).is_some()).map(|o| o.gyaml.to_string()).collect()
    }
}

fn base(logic: &str) -> &str {
    logic.rsplit('/').next().unwrap_or(logic)
}

pub fn short(logic: &str) -> String {
    let b: &str = base(logic);
    let b: &str = b.strip_suffix(".ain").unwrap_or(b);
    b.strip_suffix(".logic.module").or_else(|| b.strip_suffix(".logic.root")).unwrap_or(b).to_string()
}

pub fn nodes(rf: &Romfs, logic: &str) -> Res<Map<String, String>> {
    let rel: String = format!("{LOGIC_DIR}/{}b", base(logic));
    let mut out: Map<String, String> = Map::new();
    if !base(logic).ends_with(".ain") || !rf.has(&rel)? {
        return Ok(out);
    }
    let a: Ainb = Ainb::parse(&rf.read(&rel)?)?;
    for i in 0..a.els.len() {
        if let Some(n) = a.prop_str(i, NAME_PROP) {
            out.insert(n.to_string(), a.el_name(i).to_string());
        }
    }
    Ok(out)
}

fn trimmed(g: &str) -> String {
    match g.rsplit_once('_') {
        Some((head, tail)) if tail.len() == 4 && tail.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) => head.to_string(),
        _ => g.to_string(),
    }
}

pub fn chest_names() -> Res<Map<u64, String>> {
    let j: Json = json::parse(crate::slice::data::CATALOG_JSON)?;
    let mut out: Map<u64, String> = Map::new();
    for l in j.get("locations").and_then(|x| x.as_arr()).unwrap_or(&[]) {
        let Some(name) = l.get("name").and_then(|x| x.as_str()) else {
            continue;
        };
        for r in l.get("refs").and_then(|x| x.as_arr()).unwrap_or(&[]) {
            if let Some(h) = r.get("hash").and_then(|x| x.as_str()).and_then(|s| s.parse::<u64>().ok()) {
                out.insert(h, name.to_string());
            }
        }
    }
    Ok(out)
}

fn refs<'a>(g: &Node, by: &Map<u64, &'a Node>) -> Vec<(String, &'a Node)> {
    let mut out: Vec<(String, &'a Node)> = Vec::new();
    for r in g.get("References").and_then(|l| l.as_arr()).unwrap_or(&[]) {
        let h: Option<u64> = match r.get("Reference") {
            Some(Node::U64(x)) => Some(*x),
            Some(Node::I64(x)) => Some(*x as u64),
            _ => None,
        };
        if let Some(a) = h.and_then(|h| by.get(&h)) {
            out.push((r.get("Id").and_then(|i| i.as_str()).unwrap_or("").to_string(), a));
        }
    }
    out
}

fn links(a: &Node) -> Vec<u64> {
    a.get("Links").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter_map(|l| match l.get("Dst") {
        Some(Node::U64(x)) => Some(*x),
        Some(Node::I64(x)) => Some(*x as u64),
        _ => None,
    }).collect()
}

pub fn gates_of(rf: &Romfs, m: &Maps, p: &Place, chests: &Map<u64, String>) -> Res<Vec<Gate>> {
    let acts: &[Node] = m.acts.get(p.map).map(|v| v.as_slice()).unwrap_or(&[]);
    let by: Map<u64, &Node> = acts.iter().filter_map(|a| hash_of(a).map(|h| (h, a))).collect();
    let mut out: Vec<Gate> = Vec::new();
    for g in m.groups.get(p.map).map(|v| v.as_slice()).unwrap_or(&[]) {
        let rs: Vec<(String, &Node)> = refs(g, &by);
        let foes: Vec<&(String, &Node)> = rs.iter().filter(|r| foe(gyaml(r.1))).collect();
        let mut drives: Vec<String> = rs.iter().filter(|r| !foe(gyaml(r.1)) && DRIVES.iter().any(|d| gyaml(r.1).contains(d))).map(|r| trimmed(gyaml(r.1))).collect();
        drives.sort();
        drives.dedup();
        if foes.is_empty() || drives.is_empty() {
            continue;
        }
        let logic: &str = g.get("Logic").and_then(|l| l.as_str()).unwrap_or("");
        let names: Map<String, String> = nodes(rf, logic)?;
        let counters: Vec<&Node> = rs.iter().map(|r| r.1).filter(|a| gyaml(a).starts_with(COUNTER_ACTOR)).collect();
        let counted: Set<u64> = counters.iter().flat_map(|c| links(c)).collect();
        let boss: bool = foes.iter().any(|f| BOSSES.iter().any(|b| gyaml(f.1).contains(b)));
        let mut rows: Vec<Foe> = Vec::new();
        for (id, a) in foes.iter().map(|f| (&f.0, f.1)) {
            let Some(h) = hash_of(a) else {
                continue;
            };
            let options: Vec<String> = if boss { Vec::new() } else { p.options(a) };
            let all: Vec<String> = if boss { Vec::new() } else { p.options_as(a, true) };
            rows.push(Foe { hash: h, kind: gyaml(a).to_string(), counted: counted.contains(&h), node: names.get(id).cloned().unwrap_or_else(|| NO_NODE.to_string()), name: a.get("Name").and_then(|n| n.as_str()).filter(|n| swap_refs::name_why(n).is_some()).unwrap_or("").to_string(), options, all });
        }
        rows.sort_by_key(|f| f.hash);
        let typed: bool = rows.iter().any(|f| f.node.starts_with(TYPED));
        let mech: &str = match (counters.is_empty(), typed) {
            (false, true) => "counter+typed",
            (false, false) => COUNTER,
            (true, true) => "typed",
            (true, false) if rows.iter().any(|f| f.node.starts_with(SIMPLE)) => "simple",
            _ => "other",
        };
        let rooms: Vec<i32> = foes.iter().filter_map(|f| room(f.1)).collect();
        let locking: bool = foes.iter().any(|f| room(f.1).is_some_and(|r| p.site.locked.contains(&r)) || pos(f.1).is_some_and(|q| p.site.locks.iter().any(|l| (l[0] - q[0]).hypot(l[2] - q[2]) < swap_any::LOCK_REACH)));
        let mut names: Vec<String> = rs.iter().filter(|r| gyaml(r.1).starts_with(CHEST)).filter_map(|r| hash_of(r.1).and_then(|h| chests.get(&h)).cloned()).collect();
        names.sort();
        names.dedup();
        out.push(Gate { id: format!("{}/{}", p.map, short(logic)), map: p.map.to_string(), room: rooms.first().copied(), mech: mech.to_string(), boss, locking, drives, chests: names, foes: rows });
    }
    Ok(out)
}

pub fn scan(rf: &mut Romfs) -> Res<Vec<Gate>> {
    let m: Maps = maps(rf)?;
    let chests: Map<u64, String> = chest_names()?;
    let mut out: Vec<Gate> = Vec::new();
    let names: Vec<String> = m.acts.keys().cloned().collect();
    let t: Table = swap_fit::table()?;
    for map in &names {
        let floor: Option<Ground> = if swap_why::map_as(map, true).is_none() { ground::load(rf, map)? } else { None };
        let mut p: Place = place(&m, map, floor.as_ref());
        p.table = Some(&t);
        out.extend(gates_of(rf, &m, &p, &chests)?);
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    for w in out.windows(2) {
        if w[0].id == w[1].id {
            return Err(Error::Msg(format!("enemy gates: two groups share the id {}", w[0].id)));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::gate_data;

    #[test]
    fn names_are_cut_the_way_the_catalog_writes_them() {
        assert_eq!(short("Logic/ForestTemple_Level_Room_18_Prefab_d8e6.logic.module.ain"), "ForestTemple_Level_Room_18_Prefab_d8e6");
        assert_eq!(short("WolfosStage_d936.logic.root.ain"), "WolfosStage_d936");
        assert_eq!(trimmed("Obj_TBox_A_01_NoBake_9f3c"), "Obj_TBox_A_01_NoBake");
        assert_eq!(trimmed("Obj_TBox_A_01_NoBake"), "Obj_TBox_A_01_NoBake");
        assert!(foe("Enemy_Wolfos") && foe("Enemy_DungeonBoss_Gohma") && !foe("Enemy_Skulltula_Gold") && !foe("Obj_TBox"));
        assert_eq!(source("Enemy_Stalfos").unwrap().class, Class::Flat);
        assert_eq!(source("Enemy_Stinger").unwrap().class, Class::Fly);
        assert!(source("Enemy_Anubis").is_none());
    }

    #[test]
    fn the_shipped_gate_catalog_matches_the_game() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let got: Vec<Gate> = scan(&mut rf).unwrap();
        let text: String = gate_data::to_json(&got).pretty() + "\n";
        let path: std::path::PathBuf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/enemy_gates.json");
        if std::env::var_os(crate::slice::pins::UPDATE).is_some() {
            std::fs::write(&path, &text).unwrap();
        }
        let want: Vec<Gate> = gate_data::catalog().unwrap();
        let shipped: String = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        assert!(shipped == text || want == got, "data/enemy_gates.json no longer matches the game files: run this test with {}=1 and review the change", crate::slice::pins::UPDATE);
        let kill: Vec<&Gate> = got.iter().filter(|g| !g.boss).collect();
        let by = |m: &str| -> usize { kill.iter().filter(|g| g.mech == m).count() };
        println!("gates {} (boss or miniboss {}), counter {}, counter+typed {}, typed {}, simple {}, other {}; with a joined chest {}; locking {}", got.len(), got.len() - kill.len(), by(COUNTER), by("counter+typed"), by("typed"), by("simple"), by("other"), kill.iter().filter(|g| !g.chests.is_empty()).count(), kill.iter().filter(|g| g.locking).count());
        assert!(got.len() > 100 && by(COUNTER) >= 20);
        for g in &got {
            assert!(!g.foes.is_empty() && !g.drives.is_empty(), "{}", g.id);
            for f in &g.foes {
                for o in &f.options {
                    assert!(gate_kills::pool().contains(&o.as_str()) && !g.boss && !swap::NO_TARGET.contains(&o.as_str()), "{} {o}", g.id);
                    assert!(rf.has(&format!("Pack/Actor/{o}.pack.zs")).unwrap(), "{o}");
                }
            }
        }
    }

    #[test]
    fn every_ai_group_naming_an_enemy_outside_the_gate_catalog_is_pinned_with_its_other_members() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let m: Maps = maps(&mut rf).unwrap();
        let gated: Set<u64> = gate_data::catalog().unwrap().iter().flat_map(|g| g.foes.iter().map(|f| f.hash)).collect();
        let mut got: BTreeMap<String, String> = BTreeMap::new();
        let mut freed: usize = 0;
        for (map, groups) in &m.groups {
            let acts: &[Node] = m.acts.get(map).map(|v| v.as_slice()).unwrap_or(&[]);
            let by: Map<u64, &Node> = acts.iter().filter_map(|a| hash_of(a).map(|h| (h, a))).collect();
            for (i, g) in groups.iter().enumerate() {
                let rs: Vec<(String, &Node)> = refs(g, &by);
                let foes: Vec<&Node> = rs.iter().map(|r| r.1).filter(|a| foe(gyaml(a))).collect();
                if foes.is_empty() || foes.iter().any(|a| hash_of(a).is_some_and(|h| gated.contains(&h))) {
                    continue;
                }
                let mut kinds: Vec<String> = foes.iter().map(|a| gyaml(a).to_string()).collect();
                kinds.sort();
                let mut others: Vec<String> = rs.iter().map(|r| r.1).filter(|a| !foe(gyaml(a))).map(|a| trimmed(gyaml(a))).collect();
                others.sort();
                others.dedup();
                freed += foes.iter().filter(|a| swap_fit::source(gyaml(a)).is_ok()).count();
                let logic: String = short(g.get("Logic").and_then(|l| l.as_str()).unwrap_or(""));
                got.insert(format!("{map}|{i:02}|{logic}"), format!("{} / {}", kinds.join(" "), others.join(" ")));
            }
        }
        println!("{} AI groups name an enemy outside the gate catalog; {freed} of their enemies are of a kind All can change", got.len());
        assert!(!got.is_empty());
        crate::slice::pins::verify("enemy_groups_outside_catalog", &got);
    }

    #[test]
    fn a_walking_stand_in_stands_on_the_floor_in_the_games_own_placements() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let m: Maps = maps(&mut rf).unwrap();
        let mut lines: Vec<String> = Vec::new();
        for s in STAND_INS.iter().filter(|s| s.1 == Class::Flat) {
            let mut gaps: Vec<f32> = Vec::new();
            for (map, acts) in &m.acts {
                let here: Vec<[f32; 3]> = acts.iter().filter(|a| gyaml(a) == s.0).filter_map(pos).collect();
                if here.is_empty() {
                    continue;
                }
                let Some(g) = ground::load(&mut rf, map).unwrap() else {
                    continue;
                };
                gaps.extend(here.iter().filter_map(|p| g.floor_near(p[0], p[1], p[2], FLOOR_UP, FLOOR_DROP).map(|f| p[1] - f.0)));
            }
            gaps.sort_by(|a, b| a.total_cmp(b));
            assert!(!gaps.is_empty(), "{}: no placement over a floor", s.0);
            let mid: f32 = gaps[gaps.len() / 2];
            assert!((mid - s.2).abs() < 0.5, "{}: the game's own placements stand {mid} above the floor, the stand-in says {}", s.0, s.2);
            lines.push(format!("{}: {} placements over a floor, middle height above it {mid:.2}", s.0, gaps.len()));
        }
        println!("{}", lines.join("; "));
        assert!(lines.iter().any(|l| l.starts_with("Enemy_Beamos")));
    }
}
