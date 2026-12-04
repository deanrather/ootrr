use std::collections::BTreeMap;
use std::collections::HashMap as Map;
use std::collections::HashSet as Set;

use crate::ainb::Ainb;
use crate::byml::{Byml, Node};
use crate::difficulty::extras::{files, gyaml, pos, room, tally, EXT};
use crate::difficulty::gate_data::{Foe, Gate, COUNTER};
use crate::difficulty::{gate_kills, gate_reads};
use crate::difficulty::ground::{self, Ground};
use crate::difficulty::horde::{self, lift_of, Class, Kind};
use crate::difficulty::swap::{self, Guard, Pool};
use crate::difficulty::swap_any::{self, Fit, Site};
use crate::difficulty::swap_fit::{self, Spot, Table};
use crate::difficulty::swap_refs;
use crate::difficulty::swap_plando_stage as sps;
use crate::difficulty::swap_wide::{self as swd, Wide as Wd};
use crate::difficulty::swap_why;
use crate::difficulty::tektites;
use crate::error::{Error, Res};
use crate::json::{self, Json};
use crate::placement::hash_of;
use crate::romfs::Romfs;

pub const NOT_FOES: &[&str] = &["Gold", "Scrub", "_Dictionary", "Haribote", "Attention", "Manager", "Performer", "_Leaf"];
pub const DRIVES: &[&str] = &["Shutter", "TBox", "EnemyCounter", "Lock", "Key", "Switch", "Lift", "Web", "Crack", "Wall", "Door", "Bars", "EventRequest", "Elevator", "Block", "Platform", "Ladder", "Torch", "Kakushi", "Hookshot", "HookShot", "Target", "Bridge", "Gate"];
pub const BOSSES: &[&str] = &["DungeonBoss", "MiddleBoss"];
pub const DUNGEON_BOSS: &str = "DungeonBoss";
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
    pub wide: Option<&'a Wd>,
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
    for k in gate_kills::MINIS.iter().chain(gate_kills::ALL_ONLY.iter()) {
        m.all.entry(k).or_default();
    }
    Ok(m)
}

pub fn place<'a>(m: &Maps, map: &'a str, floor: Option<&'a Ground>) -> Place<'a> {
    let acts: &[Node] = m.acts.get(map).map(|v| v.as_slice()).unwrap_or(&[]);
    let knights: bool = acts.iter().any(|a| gyaml(a).starts_with(horde::KNIGHT_PREFIX));
    Place { map, pool: Pool { here: swap::donors_with(acts, &m.seen, &pick), all: m.all.clone() }, guard: swap::guard(map, acts, &m.seen), site: swap_any::site(acts, floor), knights, table: None, wide: None }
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
    if gate_kills::ALL_ONLY.contains(&g) {
        return swap_fit::more(g).copied();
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

pub fn source_in(g: &str, all: bool) -> Option<Kind> {
    source(g).or_else(|| if all { swap_fit::more(g).copied() } else { None })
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
        let from: Kind = source_in(gyaml(a), all)?;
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
            && !swap::kept_in(self.map, to.gyaml, all)
            && self.allowed(to)
            && swap::fits(self.map, &walk, g)
            && (!horde::percher(to.gyaml) || horde::percher(from.gyaml))
            && (!matches!(to.class, Class::Water | Class::Sand | Class::Ceiling) || to.class == from.class)
            && (to.gyaml != swap_any::LIKE_LIKE || !swap_any::TUNIC_MAPS.iter().any(|m| self.map.starts_with(m)))
            && self.pool.shape(to.gyaml).is_some();
        if !ok {
            return None;
        }
        let lifted: Site;
        let site: &Site = match self.table {
            Some(t) if all => {
                lifted = Site { fit: Some(t), ..self.site.clone() };
                &lifted
            }
            _ => &self.site,
        };
        let f: Fit = site.fit(a, &from, &walk, g.dungeon, &[])?;
        let (y, face): (f32, u32) = self.floor(a, &from)?;
        let p: [f32; 3] = pos(a)?;
        if to.class != Class::Fly && !self.site.stands([p[0], y, p[2]], face, to) {
            return None;
        }
        Some(Fit { y: Some(y + lift_of(to, g.dungeon)), big: f.big })
    }

    pub fn wide_at(&self, a: &Node, kinds: &[Kind]) -> Vec<String> {
        let (Some(w), Some(h), Some(p)) = (self.wide, hash_of(a), pos(a)) else {
            return Vec::new();
        };
        let timed: bool = self.guard.timed(a);
        let k: Kind = sps::source(gyaml(a));
        kinds.iter().filter(|t| t.gyaml != k.gyaml && (!timed || (w.sword(t.gyaml) && !swap::TIMED_NOT.contains(&t.gyaml))) && w.fits_foe(self.map, h, t.gyaml) && swap_any::wide_why_at(self.map, p, &k, t, &self.guard, &self.site, &[], true).is_ok()).map(|t| t.gyaml.to_string()).collect()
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
        gate_kills::pool_in(all).into_iter().filter_map(target).filter(|o| self.fit_as(a, o, all).is_some()).map(|o| o.gyaml.to_string()).collect()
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

#[derive(Clone, Debug, Default)]
pub struct Info {
    pub class: String,
    pub reads: Vec<String>,
    pub safe: bool,
}

pub fn nodes(rf: &Romfs, logic: &str) -> Res<Map<String, Info>> {
    let rel: String = format!("{LOGIC_DIR}/{}b", base(logic));
    let mut out: Map<String, Info> = Map::new();
    if !base(logic).ends_with(".ain") || !rf.has(&rel)? {
        return Ok(out);
    }
    let a: Ainb = Ainb::parse(&rf.read(&rel)?)?;
    for i in 0..a.els.len() {
        if let Some(n) = a.prop_str(i, NAME_PROP) {
            let rs: Vec<crate::ainb::Reader> = a.readers(i);
            out.insert(n.to_string(), Info { class: a.el_name(i).to_string(), reads: gate_reads::reads(&rs), safe: gate_reads::safe_with(&rs, &|x| a.el_name(x).to_string()) });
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

pub fn counter_doors(acts: &[Node], groups: &[Node]) -> Set<u64> {
    let by: Map<u64, &Node> = acts.iter().filter_map(|a| hash_of(a).map(|h| (h, a))).collect();
    let mut out: Set<u64> = Set::new();
    for g in groups {
        let rs: Vec<(String, &Node)> = refs(g, &by);
        if rs.iter().any(|r| gyaml(r.1).starts_with(COUNTER_ACTOR)) {
            out.extend(rs.iter().filter(|r| swap_any::locking(r.1)).filter_map(|r| hash_of(r.1)));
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

pub fn gates_of(rf: &Romfs, m: &Maps, p: &Place, chests: &Map<u64, String>, kinds: &[Kind]) -> Res<Vec<Gate>> {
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
        let names: Map<String, Info> = nodes(rf, logic)?;
        let counters: Vec<&Node> = rs.iter().map(|r| r.1).filter(|a| gyaml(a).starts_with(COUNTER_ACTOR)).collect();
        let counted: Set<u64> = counters.iter().flat_map(|c| links(c)).collect();
        let bossy: bool = foes.iter().any(|f| BOSSES.iter().any(|b| gyaml(f.1).contains(b)));
        let boss: bool = foes.iter().any(|f| gyaml(f.1).contains(DUNGEON_BOSS));
        let mut rows: Vec<Foe> = Vec::new();
        for (id, a) in foes.iter().map(|f| (&f.0, f.1)) {
            let Some(h) = hash_of(a) else {
                continue;
            };
            let options: Vec<String> = if bossy { Vec::new() } else { p.options(a) };
            let all: Vec<String> = if bossy { Vec::new() } else { p.options_as(a, true) };
            let wide: Vec<String> = if boss { Vec::new() } else { p.wide_at(a, kinds) };
            let info: Option<&Info> = names.get(id);
            rows.push(Foe { hash: h, kind: gyaml(a).to_string(), counted: counted.contains(&h), node: info.map(|n| n.class.clone()).unwrap_or_else(|| NO_NODE.to_string()), name: a.get("Name").and_then(|n| n.as_str()).filter(|n| swap_refs::name_why(n).is_some()).unwrap_or("").to_string(), options, all, reads: info.map(|n| n.reads.clone()).unwrap_or_default(), safe: info.is_some_and(|n| n.safe), wide });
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
    let w: Wd = Wd::plan()?;
    let every: Vec<Node> = m.acts.values().flatten().cloned().collect();
    let mut kinds: Vec<Kind> = Vec::new();
    for k in swd::kill_kinds()? {
        if rf.has(&sps::pack(crate::difficulty::copies::origin(k.gyaml)))? && sps::donor_for(&every, &m.seen, k.gyaml).is_some_and(|x| !sps::blocked(x.1, k.gyaml)) {
            kinds.push(k);
        }
    }
    for map in &names {
        let floor: Option<Ground> = if swap_why::map_as(map, true).is_none() { ground::load(rf, map)? } else { None };
        let mut p: Place = place(&m, map, floor.as_ref());
        p.table = Some(&t);
        p.wide = Some(&w);
        out.extend(gates_of(rf, &m, &p, &chests, &kinds)?);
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
        let path: std::path::PathBuf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/gates.json");
        let file: String = std::fs::read_to_string(&path).unwrap();
        let hand: crate::json::Json = crate::json::parse(&file).unwrap();
        let text: String = gate_data::file_text(&gate_data::to_json(&got, &hand).unwrap());
        if std::env::var_os(crate::slice::pins::UPDATE).is_some() {
            let out: String = if file.contains("\r\n") { text.replace('\n', "\r\n") } else { text.clone() };
            std::fs::write(&path, out).unwrap();
        }
        let want: Vec<Gate> = gate_data::scanned().unwrap();
        let shipped: String = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        assert!(shipped == text || want == got, "the scan part of data/gates.json no longer matches the game files: run this test with {}=1 and review the change", crate::slice::pins::UPDATE);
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
    fn a_timed_kill_room_takes_only_wide_kinds_a_sword_beats_in_time() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let m: Maps = maps(&mut rf).unwrap();
        let w: Wd = Wd::plan().unwrap();
        let mut timed: usize = 0;
        let mut given: usize = 0;
        for g in gate_data::catalog().unwrap().iter().filter(|g| !g.boss) {
            let p: Place = place(&m, &g.map, None);
            let acts: &[Node] = m.acts.get(&g.map).map(|v| v.as_slice()).unwrap_or(&[]);
            for f in &g.foes {
                let Some(a) = acts.iter().find(|a| hash_of(a) == Some(f.hash)) else {
                    continue;
                };
                if !p.guard.timed(a) {
                    continue;
                }
                timed += 1;
                given += usize::from(!f.wide.is_empty());
                for k in &f.wide {
                    assert!(w.sword(k) && !swap::TIMED_NOT.contains(&k.as_str()), "{} {:x}: {k}", g.id, f.hash);
                }
            }
        }
        println!("kill-room foes in timed rooms {timed}, with a wide kind {given}");
        assert!(timed > 0 && given > 0);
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
    fn a_walker_offered_for_a_keese_spot_stands_on_floor_within_reach_and_the_perches_high_over_the_floor_take_none() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let m: Maps = maps(&mut rf).unwrap();
        let t: Table = swap_fit::table().unwrap();
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let mut walkers: usize = 0;
        let mut fliers: usize = 0;
        let mut spots: usize = 0;
        let mut lines: Vec<String> = Vec::new();
        let mut maps_done: BTreeMap<String, Option<Ground>> = BTreeMap::new();
        for g in gates.iter().filter(|g| !g.boss && g.foes.iter().any(|f| f.node.starts_with(TYPED) && f.kind.starts_with("Enemy_Keese"))) {
            if !maps_done.contains_key(&g.map) {
                maps_done.insert(g.map.clone(), ground::load(&mut rf, &g.map).unwrap());
            }
            let mut p: Place = place(&m, &g.map, maps_done[&g.map].as_ref());
            p.table = Some(&t);
            let acts: &[Node] = m.acts.get(&g.map).map(|v| v.as_slice()).unwrap_or(&[]);
            for f in g.foes.iter().filter(|f| f.kind.starts_with("Enemy_Keese")) {
                let a: &Node = acts.iter().find(|a| hash_of(a) == Some(f.hash)).unwrap_or_else(|| panic!("{} {:x} {} {}", g.id, f.hash, g.map, acts.len()));
                let Some(from) = source(&f.kind) else {
                    continue;
                };
                let at: [f32; 3] = pos(a).unwrap();
                let below: Option<f32> = p.site.ground.and_then(|gr| gr.floor_near(at[0], at[1], at[2], FLOOR_UP, 200.0)).map(|x| at[1] - x.0);
                spots += 1;
                let mut got: Vec<String> = Vec::new();
                for o in p.options_as(a, true) {
                    let k: Kind = target(&o).unwrap();
                    let fit: Fit = p.fit_as(a, &k, true).unwrap();
                    if k.class == Class::Fly {
                        fliers += 1;
                    } else {
                        walkers += 1;
                        let (y, _): (f32, u32) = p.floor(a, &from).unwrap();
                        assert_eq!(fit.y, Some(y + lift_of(&k, p.guard.dungeon)), "{} {:x} {o}", g.id, f.hash);
                        assert!(at[1] - lift_of(&from, p.guard.dungeon) - y < FLOOR_DROP + 0.01 && y - (at[1] - lift_of(&from, p.guard.dungeon)) < FLOOR_UP + 0.01, "{} {:x} {o}: the walker is placed off the floor", g.id, f.hash);
                    }
                    got.push(o);
                }
                lines.push(format!("{} {:x} {} height over the floor {:?}: {:?}", g.id, f.hash, f.kind, below.map(|b| (b * 10.0).round() / 10.0), got));
            }
        }
        println!("{}", lines.join("\n"));
        println!("{spots} Keese spots in typed kill rooms: {walkers} walker options, {fliers} flier options");
        assert!(spots > 20);
        let walk: Vec<&str> = gate_kills::pool().into_iter().filter(|g| target(g).is_some_and(|k| k.class != Class::Fly)).collect();
        let shadow: &Gate = gates.iter().find(|g| g.id.ends_with("Prefab_95d1")).unwrap();
        let mut p: Place = place(&m, &shadow.map, maps_done[&shadow.map].as_ref());
        p.table = Some(&t);
        let acts: &[Node] = m.acts.get(&shadow.map).map(|v| v.as_slice()).unwrap_or(&[]);
        for f in shadow.foes.iter().filter(|f| f.kind == "Enemy_Keese") {
            let a: &Node = acts.iter().find(|a| hash_of(a) == Some(f.hash)).unwrap();
            assert!(walk.iter().all(|w| p.fit_as(a, &target(w).unwrap(), true).is_none()), "{:x}: a walker would hang in the air at the Keese spot", f.hash);
        }
    }

    #[test]
    #[ignore]
    fn the_first_rule_that_refuses_each_kind_at_every_foe_of_the_typed_rooms_all_opens() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let m: Maps = maps(&mut rf).unwrap();
        let t: Table = swap_fit::table().unwrap();
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<crate::difficulty::gate_data::Rule> = gate_data::rules().unwrap();
        let cands: Vec<(Kind, &str)> = gate_kills::pool_in(true).into_iter().filter_map(|n| target(n).map(|k| (k, n))).collect();
        println!("candidate kinds in the All pool: {}", cands.len());
        for (to, name) in &cands {
            println!("  kind {name} class {:?} body {:?}", to.class, t.body(tektites::plain(name)).map(|b| (b.anchors.clone(), b.needs, b.enters_voids)));
        }
        let mut grounds: BTreeMap<String, Option<Ground>> = BTreeMap::new();
        let mut total: BTreeMap<&str, usize> = BTreeMap::new();
        let mut kinds_ok: BTreeMap<String, usize> = BTreeMap::new();
        let mut foes: usize = 0;
        let mut freed: usize = 0;
        for g in gates.iter().filter(|g| crate::difficulty::gate_plan::typed_mech(g) && !g.boss) {
            if let Err(w) = crate::difficulty::gate_plan::room_in(g, &rules, true) {
                println!("CLOSED {} mech {}: {w:?}", g.id, g.mech);
                continue;
            }
            let room: crate::difficulty::gate_plan::Room = crate::difficulty::gate_plan::room_in(g, &rules, true).unwrap();
            if !grounds.contains_key(&g.map) {
                grounds.insert(g.map.clone(), ground::load(&mut rf, &g.map).unwrap());
            }
            let mut p: Place = place(&m, &g.map, grounds[&g.map].as_ref());
            p.table = Some(&t);
            let acts: &[Node] = m.acts.get(&g.map).map(|v| v.as_slice()).unwrap_or(&[]);
            println!("ROOM {} mech {} rule {}", g.id, g.mech, room.rule.is_some());
            for f in g.foes.iter().filter(|f| crate::difficulty::gate_plan::waits_on(g, f)) {
                let a: &Node = acts.iter().find(|a| hash_of(a) == Some(f.hash)).unwrap();
                let at: [f32; 3] = pos(a).unwrap_or([0.0; 3]);
                let head: String = format!("  {:x} {} at ({:.0} {:.0} {:.0})", f.hash, f.kind, at[0], at[1], at[2]);
                if let Some(w) = crate::difficulty::gate_plan::foe_why_in(g, f, true) {
                    println!("{head}: foe refused: {w:?}");
                    continue;
                }
                foes += 1;
                let Some(from) = source(&f.kind) else {
                    println!("{head}: no source kind");
                    continue;
                };
                let old: Option<&'static gate_kills::RoomKind> = gate_kills::of(&f.kind);
                let mut by: BTreeMap<&str, usize> = BTreeMap::new();
                let mut ok: Vec<&str> = Vec::new();
                for (to, name) in &cands {
                    let why: Option<&str> = why_not(&p, a, &from, to, name, g, room.rule.is_some(), old);
                    match why {
                        Some(w) => {
                            *by.entry(w).or_insert(0) += 1;
                            *total.entry(w).or_insert(0) += 1;
                        }
                        None => {
                            ok.push(name);
                            *kinds_ok.entry(name.to_string()).or_insert(0) += 1;
                        }
                    }
                }
                if !ok.is_empty() {
                    freed += 1;
                }
                let sp: String = p.measured(&a).map(|(_, s)| format!("spot offers {:?} voids {:?} nearest {:?}", s.at.as_ref().map(|x| &x.offers), s.at.as_ref().and_then(|x| x.has_voids), s.nearest)).unwrap_or_else(|| "spot unmeasured".to_string());
                println!("{head}: pass {ok:?}; refused by {by:?}\n      {sp}");
            }
        }
        println!("TOTAL over {foes} changeable foes x {} kinds: {total:?}", cands.len());
        println!("{freed} foes keep at least one kind; kinds passing: {kinds_ok:?}");
    }

    #[test]
    fn the_kill_room_foes_with_no_all_kind_candidate_are_split_by_old_kind_and_the_rule_that_refuses_each_kind() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let m: Maps = maps(&mut rf).unwrap();
        let t: Table = swap_fit::table().unwrap();
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<crate::difficulty::gate_data::Rule> = gate_data::rules().unwrap();
        let cands: Vec<(Kind, &str)> = gate_kills::pool_in(true).into_iter().filter_map(|n| target(n).map(|k| (k, n))).collect();
        let mut grounds: BTreeMap<String, Option<Ground>> = BTreeMap::new();
        let mut by_old: BTreeMap<String, BTreeMap<&str, usize>> = BTreeMap::new();
        let mut by_pair: BTreeMap<(String, &str), usize> = BTreeMap::new();
        let mut every: BTreeMap<&str, usize> = BTreeMap::new();
        let mut total: usize = 0;
        let mut boss_gate: BTreeMap<String, usize> = BTreeMap::new();
        let mut no_source: BTreeMap<String, usize> = BTreeMap::new();
        for g in gates.iter() {
            let Ok(room) = crate::difficulty::gate_plan::room_in(g, &rules, true) else {
                continue;
            };
            if !grounds.contains_key(&g.map) {
                grounds.insert(g.map.clone(), ground::load(&mut rf, &g.map).unwrap());
            }
            let mut p: Place = place(&m, &g.map, grounds[&g.map].as_ref());
            p.table = Some(&t);
            let acts: &[Node] = m.acts.get(&g.map).map(|v| v.as_slice()).unwrap_or(&[]);
            for f in g.foes.iter().filter(|f| crate::difficulty::gate_plan::waits_on(g, f) && f.all.is_empty() && crate::difficulty::gate_plan::foe_why_in(g, f, true).is_none()) {
                if crate::difficulty::gate_refuse::cause(&room, f, true) != Some(crate::difficulty::gate_refuse::Cause::NoCandidate) {
                    continue;
                }
                total += 1;
                if g.boss {
                    *boss_gate.entry(f.kind.clone()).or_insert(0) += 1;
                    continue;
                }
                let a: &Node = acts.iter().find(|a| hash_of(a) == Some(f.hash)).unwrap();
                let Some(from) = source_in(&f.kind, true) else {
                    *no_source.entry(f.kind.clone()).or_insert(0) += 1;
                    continue;
                };
                let mut by: BTreeMap<&str, usize> = BTreeMap::new();
                for (to, name) in &cands {
                    let w: &str = why_not(&p, a, &from, to, name, g, room.rule.is_some(), gate_kills::of(&f.kind)).unwrap_or("00 passes");
                    *by.entry(w).or_insert(0) += 1;
                    *every.entry(w).or_insert(0) += 1;
                }
                let top: &str = by.iter().max_by_key(|(w, n)| (**n, std::cmp::Reverse(**w))).map(|x| *x.0).unwrap();
                *by_pair.entry((f.kind.clone(), top)).or_insert(0) += 1;
                let o: &mut BTreeMap<&str, usize> = by_old.entry(f.kind.clone()).or_default();
                for w in by.keys() {
                    *o.entry(w).or_insert(0) += 1;
                }
                println!("NOCAND {} {:x} {} class {:?} {by:?}", g.id, f.hash, f.kind, from.class);
            }
        }
        println!("no-candidate foes: {total}; in a boss or miniboss gate, whose catalog lists no kinds at all: {boss_gate:?}; kind with no source row: {no_source:?}");
        println!("by old kind and most common refusing rule: {by_pair:?}");
        println!("foes each rule refuses at least one kind of, by old kind: {by_old:?}");
        println!("kind refusals over all those foes: {every:?}");
        assert!(boss_gate.is_empty(), "{boss_gate:?}");
        assert_eq!((total, no_source.values().sum::<usize>()), (19, 0),"{no_source:?}");
        assert!(!every.contains_key("00 passes"), "{every:?}");
    }

    fn why_not(p: &Place, a: &Node, from: &Kind, to: &Kind, name: &str, g: &Gate, ruled: bool, old: Option<&'static gate_kills::RoomKind>) -> Option<&'static str> {
        let walk: Kind = if to.class == Class::Mini { Kind { class: Class::Flat, ..*to } } else { *to };
        let gd: &Guard = &p.guard;
        let family: bool = gyaml(a).starts_with(to.gyaml) || to.gyaml.starts_with(gyaml(a));
        if family {
            return Some("01 same family");
        }
        let barred: bool = if gd.dungeon { room(a).is_none_or(|r| gd.banned.contains(&r)) } else { gd.barred(a) };
        if barred {
            return Some("02 spot barred by the guard");
        }
        if swap_why::map_as(p.map, true).is_some() {
            return Some("03 map rule");
        }
        if gd.timed(a) && !gate_kills::blade(to.gyaml) {
            return Some("04 timed room needs a blade");
        }
        if let Some(Err(w)) = p.measured(a).map(|(t, s)| t.why(tektites::plain(to.gyaml), s)) {
            return Some(match w {
                swap_why::Why::FitWide => "05a fit table: too wide for the measured spot",
                swap_why::Why::FitTall => "05b fit table: too tall",
                swap_why::Why::FitMedium => "05c fit table: medium (air, ground, ceiling) does not match the spot",
                swap_why::Why::FitRoof => "05d fit table: no roof for a ceiling kind",
                swap_why::Why::FitNeighbour => "05e fit table: a neighbour too close for a big kind",
                swap_why::Why::FitCap => "05f fit table: kind capped at zero",
                swap_why::Why::FitNoSize => "05g fit table: kind has no body size",
                swap_why::Why::FitVoid => "05i fit table: a void-entering kind beside a void",
                swap_why::Why::FitAir => "05j fit table: a kind that does not fly or fall at a spot in the air",
                swap_why::Why::FitWater => "05k fit table: a void-entering kind near water",
                _ => "05h fit table: other",
            });
        }
        if swap::NO_TARGET.contains(&to.gyaml) || swap::kept_in(p.map, to.gyaml, true) || !p.allowed(to) {
            return Some("06 no-target, kept or knight rule");
        }
        if !swap::fits(p.map, &walk, gd) {
            return Some("07 swap::fits (blaster, home-only, ceiling, rising)");
        }
        if horde::percher(to.gyaml) && !horde::percher(from.gyaml) {
            return Some("08 percher");
        }
        if matches!(to.class, Class::Water | Class::Sand | Class::Ceiling) && to.class != from.class {
            return Some("09 water, sand or ceiling class change");
        }
        if to.gyaml == swap_any::LIKE_LIKE && swap_any::TUNIC_MAPS.iter().any(|m| p.map.starts_with(m)) {
            return Some("10 Like Like on a tunic map");
        }
        if p.pool.shape(to.gyaml).is_none() {
            return Some("11 no shape in the pool");
        }
        if p.site.fit(a, from, &walk, gd.dungeon, &[]).is_none() {
            return Some("12 open-space fit (site.fit)");
        }
        let Some((y, face)) = p.floor(a, from) else {
            return Some("13 no floor within reach under the spot");
        };
        let at: [f32; 3] = pos(a)?;
        if to.class != Class::Fly && !p.site.stands([at[0], y, at[2]], face, to) {
            return Some("14 walker does not stand on the floor");
        }
        let Some(k) = gate_kills::of(name) else {
            return Some("15 no kill-table row");
        };
        if gate_kills::needs_items(k) {
            return Some("16 kind needs adult items");
        }
        if gate_kills::banned(&g.id, k.gyaml) {
            return Some("17 banned in this room");
        }
        if !ruled && swap::child(&g.map) && gate_kills::mini(k.gyaml) {
            return Some("18 mini in a child room");
        }
        if !(ruled || old.is_some_and(|o| gate_kills::covers(o.gyaml, k.gyaml))) {
            return Some("19 does not cover the kill ways of the old kind");
        }
        None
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

    #[test]
    fn the_bake_says_why_an_open_kill_room_foe_has_no_every_kind() {
        use crate::difficulty::enemy_data as ed;
        use crate::difficulty::gate_plan as gp;
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: Romfs = Romfs::open(std::path::Path::new(&root)).unwrap();
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<gate_data::Rule> = crate::difficulty::gate_derive::rules_for(true).unwrap();
        let mut want: Map<u64, &str> = Map::new();
        for g in &gates {
            if gp::room_every(g, &rules, true).is_err() {
                continue;
            }
            for f in g.foes.iter().filter(|f| gp::changeable_at(g, f, true, true) && f.wide.is_empty()) {
                want.insert(f.hash, g.map.as_str());
            }
        }
        let m: Maps = maps(&mut rf).unwrap();
        let w: Wd = Wd::plan().unwrap();
        let kinds: Vec<Kind> = swd::kill_kinds().unwrap();
        let d: &ed::Data = ed::data().unwrap();
        let mut foes: BTreeMap<String, usize> = BTreeMap::new();
        let mut pairs: BTreeMap<String, usize> = BTreeMap::new();
        let maps_of: std::collections::BTreeSet<&str> = want.values().copied().collect();
        for map in maps_of {
            let floor: Option<Ground> = if swap_why::map_as(map, true).is_none() { ground::load(&mut rf, map).unwrap() } else { None };
            let p: Place = place(&m, map, floor.as_ref());
            for a in m.acts.get(map).map(|v| v.as_slice()).unwrap_or(&[]) {
                let Some(h) = hash_of(a).filter(|h| want.contains_key(h)) else {
                    continue;
                };
                let why: String = if p.guard.timed(a) {
                    "timed room".to_string()
                } else if w.spot(map, h).is_none() {
                    "no spot in the fit table".to_string()
                } else {
                    let at: Vec<&ed::Placement> = d.placements.iter().filter(|x| x.hash == Some(h)).collect();
                    let k: Kind = sps::source(gyaml(a));
                    let q: [f32; 3] = pos(a).unwrap_or_default();
                    let mut by: BTreeMap<String, usize> = BTreeMap::new();
                    for t in kinds.iter().filter(|t| t.gyaml != k.gyaml) {
                        let r: String = if at.is_empty() {
                            "no enemy-data placement".to_string()
                        } else if !d.kind(t.gyaml).is_some_and(|dk| at.iter().all(|x| ed::fits(dk, x))) {
                            "enemy data fits".to_string()
                        } else if !w.fits_foe(map, h, t.gyaml) {
                            "plando spot checks".to_string()
                        } else {
                            match swap_any::wide_why(map, q, &k, t, &p.guard, &p.site, &[]) {
                                Err(e) => format!("spot rule {}", e.key()),
                                Ok(_) => "allowed".to_string(),
                            }
                        };
                        *pairs.entry(r.clone()).or_insert(0) += 1;
                        *by.entry(r).or_insert(0) += 1;
                    }
                    by.into_iter().max_by_key(|x| x.1).map(|x| x.0).unwrap_or_default()
                };
                *foes.entry(why).or_insert(0) += 1;
            }
        }
        println!("BAKE {} open changeable kill-room foes have no every_kind", want.len());
        println!("BAKE per foe, the check that refuses most of its kinds: {foes:?}");
        println!("BAKE (foe, kind) pairs by first refusing check: {pairs:?}");
        assert!(!want.is_empty());
    }
}
