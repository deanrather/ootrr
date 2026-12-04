use std::collections::HashMap as Map;
use std::collections::HashSet as Set;

use crate::byml::Node as Nd;
use crate::difficulty::ambush::GROUPS as STREAMS;
use crate::difficulty::extras::{gyaml as gy, tally, KEYS, OWN, TIED};
use crate::difficulty::gate_data::Gate as Gt;
use crate::difficulty::gate_plan::waits_on;
use crate::difficulty::swap::{COUNTER, EXTRA_KEYS};
use crate::difficulty::swap_why::Why as W;
use crate::placement::hash_of as hof;

pub const AI_GROUPS: &str = "AiGroups";
pub const EVENT_ACTOR: &str = "EventRequestActor";
pub const NPC: &str = "Npc_";
pub const SCRUB: &str = "Scrub";
pub const EVENT_KEY: &str = "Event";
pub const DATA_KEY: &str = "GameData";
pub const DROP_KEY: &str = "Drop__";
pub const ENEMY: &str = "Enemy_";
pub const ANCHOR: &str = "DestinationAnchor";
pub const RAILS: &str = "Rails";
pub const ALL_KEYS: &[&str] = &["IsForceActive", "Links", "Name", "Rails"];
pub const NAMES_FLOW: &[&str] = &[
    "ForestTemple_Room07",
    "ForestTemple_Room19",
    "BottomOfTheWell_Room01",
    "ShadowTemple_Room12",
    "SpiritTemple_Room04",
    "InsideGanonCastle_Room15",
    "Bubble_Green_ForestTemple_1",
    "Bubble_Green_ForestTemple_2",
    "BlueBubble_00",
    "Room06TektiteBlue00",
    "Room06TektiteBlue01",
    "Room06TektiteBlue02",
    "Room02_ShellBlade01",
    "Stalfos_A",
    "Stalfos_B",
    "Stalfos_C",
    "Floormaster01InsideGanonCastle17",
    "Floormaster02InsideGanonCastle17",
    "Floormaster03InsideGanonCastle17",
    "Floormaster04InsideGanonCastle17",
    "Floormaster05InsideGanonCastle17",
    "Floormaster06InsideGanonCastle17",
    "Floormaster07InsideGanonCastle17",
    "Floormaster08InsideGanonCastle17",
    "Floormaster09InsideGanonCastle17",
    "Wallmaster01InsideGanonCastle17",
    "Wallmaster02InsideGanonCastle17",
    "Wallmaster03InsideGanonCastle17",
    "WallmasterSpritTemple19",
];
pub const NAMES_LOGIC: &[&str] = &[
    "OverRideHomePosTektiteBlue01",
    "OverRideHomePosTektiteBlue02",
    "OverRideHomePosTektiteRed01",
    "OverRideHomePosTektiteRed02",
    "OverRideHomePosTektiteRed02_B",
    "OverRideHomePosTektiteRed03",
    "Tektite00",
    "Tektite04",
    "ZoraRiver_TektiteBlue_00",
    "ZoraRiver_TektiteBlue_01",
    "ForestTemple_Room11",
    "Room02_Spike01",
    "Room02_Spike02",
    "Room02_Spike03",
    "Default",
];
pub const NAMES_ELSEWHERE: &[&str] = &["Irregular", "Octorok_00"];

#[derive(Clone, Debug, Default)]
pub struct Refs {
    pub stream: Map<u64, u32>,
    pub group: Map<u64, u32>,
    pub links: Map<u64, Vec<String>>,
    pub kinds: Map<u64, String>,
    pub out: Map<u64, Vec<u64>>,
    pub rails: Set<u64>,
    pub own: Map<u64, u32>,
}

impl Refs {
    pub fn add(&mut self, root: &Nd) {
        for k in STREAMS {
            if let Some(v) = root.get(k) {
                tally(v, &mut self.stream);
            }
        }
        for g in root.get(AI_GROUPS).and_then(|g| g.as_arr()).unwrap_or(&[]) {
            for r in g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]) {
                if let Some(v) = r.get("Reference") {
                    tally(v, &mut self.group);
                }
            }
        }
        for a in root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]) {
            let me: Option<u64> = hof(a);
            if let Some(h) = me {
                self.kinds.insert(h, gy(a).to_string());
                if a.get(RAILS).is_some() {
                    self.rails.insert(h);
                }
                let mine: usize = ["Links", RAILS].iter().flat_map(|k| a.get(k).and_then(|l| l.as_arr()).unwrap_or(&[])).filter(|l| l.get("Src") == Some(&Nd::U64(h))).count();
                if mine > 0 {
                    *self.own.entry(h).or_insert(0) += mine as u32;
                }
            }
            let Some(l) = a.get("Links") else {
                continue;
            };
            let mut to: Map<u64, u32> = Map::new();
            tally(l, &mut to);
            for h in to.into_keys().filter(|h| Some(*h) != me) {
                self.links.entry(h).or_default().push(gy(a).to_string());
                if let Some(m) = me.filter(|_| gy(a).starts_with(ENEMY)) {
                    self.out.entry(m).or_default().push(h);
                }
            }
        }
    }

    pub fn bound(&self, h: u64) -> Option<W> {
        if self.rails.contains(&h) {
            return Some(W::Rails);
        }
        let to: Vec<&str> = self.out.get(&h).map(|v| v.iter().map(|d| self.kinds.get(d).map(|s| s.as_str()).unwrap_or("")).collect()).unwrap_or_default();
        link_bound(&to)
    }
}

pub fn link_bound(to: &[&str]) -> Option<W> {
    if to.iter().any(|g| g.starts_with(EVENT_ACTOR)) {
        Some(W::LinkEvent)
    } else if to.iter().any(|g| g.starts_with(ENEMY)) {
        Some(W::LinkEnemy)
    } else if to.iter().any(|g| *g != ANCHOR) {
        Some(W::LinkObject)
    } else {
        None
    }
}

pub fn name_why(n: &str) -> Option<W> {
    if NAMES_FLOW.contains(&n) {
        Some(W::NameFlow)
    } else if NAMES_LOGIC.contains(&n) {
        Some(W::NameRead)
    } else {
        None
    }
}

pub fn extra_why(a: &Nd, why: &Map<u64, W>) -> Option<W> {
    let Nd::Map(m) = a else {
        return Some(W::NoHash);
    };
    let name: Option<&str> = a.get("Name").and_then(|n| n.as_str());
    let named: Option<W> = name.and_then(name_why);
    if named == Some(W::NameFlow) {
        return named;
    }
    if !m.iter().all(|e| KEYS.contains(&e.0.as_str()) || EXTRA_KEYS.contains(&e.0.as_str()) || ALL_KEYS.contains(&e.0.as_str())) {
        return Some(W::ExtraKey);
    }
    let linked: bool = a.get("Links").is_some() || a.get(RAILS).is_some();
    if let Some(w) = hof(a).filter(|_| linked).and_then(|h| why.get(&h)) {
        return Some(*w);
    }
    named
}

pub fn waited(gates: &[Gt]) -> Set<u64> {
    gates.iter().flat_map(|g| g.foes.iter().filter(|f| waits_on(g, f)).map(|f| f.hash)).collect()
}

pub fn link_why(from: &[String]) -> W {
    let any = |f: &dyn Fn(&str) -> bool| from.iter().any(|s| f(s));
    if any(&|s| s.starts_with(COUNTER)) {
        W::RefCounter
    } else if any(&|s| s.starts_with(EVENT_ACTOR)) {
        W::RefEvent
    } else if any(&|s| s.contains(SCRUB)) {
        W::RefScrub
    } else if any(&|s| s.starts_with(NPC)) {
        W::RefNpc
    } else {
        W::RefLink
    }
}

pub fn held(seen: &Map<u64, u32>, r: &Refs, waited: &Set<u64>) -> (Map<u64, u32>, Map<u64, W>) {
    let mut out: Map<u64, u32> = seen.clone();
    let mut why: Map<u64, W> = Map::new();
    for (h, n) in out.iter_mut() {
        let grouped: u32 = r.group.get(h).copied().unwrap_or(0);
        let gate: bool = grouped > 0 && waited.contains(h);
        let loose: u32 = r.stream.get(h).copied().unwrap_or(0) + r.own.get(h).copied().unwrap_or(0) + if gate { 0 } else { grouped };
        *n = n.saturating_sub(loose);
        if *n == OWN || (loose == 0 && *n < OWN) {
            continue;
        }
        let w: W = match r.links.get(h) {
            _ if gate => W::RefGate,
            Some(l) => link_why(l),
            None => W::Referenced,
        };
        why.insert(*h, w);
    }
    for h in r.out.keys().chain(r.rails.iter()) {
        if let Some(w) = r.bound(*h) {
            why.entry(*h).or_insert(w);
        }
    }
    (out, why)
}

pub fn undropped(a: &Nd) -> Nd {
    let mut b: Nd = a.clone();
    if let Some(Nd::Map(d)) = a.get("Dynamic") {
        b.set("Dynamic", Nd::Map(d.iter().filter(|e| !e.0.contains(DROP_KEY)).cloned().collect()));
    }
    b
}

pub fn tied_why(a: &Nd) -> W {
    let keys: Vec<&str> = match a.get("Dynamic") {
        Some(Nd::Map(m)) => m.iter().map(|e| e.0.as_str()).collect(),
        _ => Vec::new(),
    };
    if keys.iter().any(|k| k.contains(EVENT_KEY)) {
        W::TiedEvent
    } else if keys.iter().any(|k| k.contains(DATA_KEY)) {
        W::TiedGameData
    } else {
        W::Tied
    }
}

pub fn carry(a: &Nd, n: &mut Nd) {
    let kept: Vec<(String, Nd)> = match a.get("Dynamic") {
        Some(Nd::Map(old)) => old.iter().filter(|e| TIED.iter().any(|t| e.0.contains(t))).cloned().collect(),
        _ => Vec::new(),
    };
    if kept.is_empty() {
        return;
    }
    let mut d: Vec<(String, Nd)> = match n.get("Dynamic") {
        Some(Nd::Map(d)) => d.iter().filter(|e| !kept.iter().any(|k| k.0 == e.0)).cloned().collect(),
        _ => Vec::new(),
    };
    d.extend(kept);
    d.sort_by(|x, y| x.0.cmp(&y.0));
    n.set("Dynamic", Nd::Map(d));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: &str) -> Nd {
        Nd::Str(t.to_string())
    }

    fn actor(g: &str, h: u64, extra: Vec<(&str, Nd)>) -> Nd {
        let mut m: Vec<(String, Nd)> = vec![("Gyaml".to_string(), s(g)), ("Hash".to_string(), Nd::U64(h)), ("Phive".to_string(), Nd::Map(vec![("Placement".to_string(), Nd::Map(vec![("ID".to_string(), Nd::U64(h))]))]))];
        m.extend(extra.into_iter().map(|(k, v)| (k.to_string(), v)));
        m.sort_by(|x, y| x.0.cmp(&y.0));
        Nd::Map(m)
    }

    fn link(src: u64, dst: u64) -> Nd {
        Nd::Arr(vec![Nd::Map(vec![("Dst".to_string(), Nd::U64(dst)), ("Name".to_string(), s("Reference")), ("Src".to_string(), Nd::U64(src))])])
    }

    fn group(h: u64, refs: &[u64]) -> Nd {
        let rs: Vec<Nd> = refs.iter().map(|r| Nd::Map(vec![("Id".to_string(), s("x")), ("Reference".to_string(), Nd::U64(*r))])).collect();
        Nd::Map(vec![("Hash".to_string(), Nd::U64(h)), ("References".to_string(), Nd::Arr(rs))])
    }

    #[test]
    fn streaming_lists_and_groups_that_wait_on_nothing_do_not_hold_an_enemy() {
        let acts: Vec<Nd> = vec![
            actor("Enemy_Keese", 1, vec![]),
            actor("Enemy_Keese", 2, vec![]),
            actor("Enemy_Keese", 3, vec![]),
            actor("Enemy_Keese", 4, vec![]),
            actor("Enemy_Keese", 5, vec![]),
            actor("Enemy_Keese", 6, vec![]),
            actor("Enemy_Keese", 7, vec![]),
            actor("Obj_EnemyCounter", 90, vec![("Links", link(90, 3))]),
            actor("EventRequestActor", 91, vec![("Links", link(91, 4))]),
            actor("Npc_Hylia", 92, vec![("Links", link(92, 5))]),
            actor("Enemy_Deku_Scrub_Mad", 93, vec![("Links", link(93, 6))]),
            actor("Obj_Switch", 94, vec![("Links", link(94, 7))]),
        ];
        let root: Nd = Nd::Map(vec![
            ("Actors".to_string(), Nd::Arr(acts)),
            ("AiGroups".to_string(), Nd::Arr(vec![group(80, &[1, 2])])),
            ("FarDeleteGroups".to_string(), Nd::Arr(vec![Nd::Arr(vec![Nd::U64(1), Nd::U64(2)])])),
            ("SimultaneousGroups".to_string(), Nd::Arr(vec![Nd::Arr(vec![Nd::U64(1), Nd::U64(3)])])),
        ]);
        let mut seen: Map<u64, u32> = Map::new();
        tally(&root, &mut seen);
        let mut r: Refs = Refs::default();
        r.add(&root);
        let waited: Set<u64> = [2].into_iter().collect();
        let (n, why): (Map<u64, u32>, Map<u64, W>) = held(&seen, &r, &waited);
        assert_eq!((seen[&1], n[&1]), (5, OWN));
        assert!(!why.contains_key(&1));
        assert_eq!(why.get(&2), Some(&W::RefGate));
        assert_eq!(why.get(&3), Some(&W::RefCounter));
        assert_eq!(why.get(&4), Some(&W::RefEvent));
        assert_eq!(why.get(&5), Some(&W::RefNpc));
        assert_eq!(why.get(&6), Some(&W::RefScrub));
        assert_eq!(why.get(&7), Some(&W::RefLink));
        assert_eq!((n[&2], n[&3]), (OWN + 1, OWN + 1));
    }

    #[test]
    fn drop_keys_are_carried_and_event_and_game_data_keys_each_keep_their_own_reason() {
        let drop: Nd = actor("Enemy_Keese", 1, vec![("Dynamic", Nd::Map(vec![("Drop__DropTable".to_string(), s("T")), ("Old".to_string(), Nd::Bool(true))]))]);
        assert_eq!(undropped(&drop).get("Dynamic"), Some(&Nd::Map(vec![("Old".to_string(), Nd::Bool(true))])));
        let ev: Nd = actor("Enemy_Keese", 2, vec![("Dynamic", Nd::Map(vec![("Drop__DropTable".to_string(), s("T")), ("TalkEventName".to_string(), s("E"))]))]);
        assert_eq!(tied_why(&undropped(&ev)), W::TiedEvent);
        let gd: Nd = actor("Enemy_Keese", 3, vec![("Dynamic", Nd::Map(vec![("GameDataAttention".to_string(), s("G"))]))]);
        assert_eq!(tied_why(&gd), W::TiedGameData);
        let mut n: Nd = actor("Enemy_Poe", 1, vec![("Dynamic", Nd::Map(vec![("New".to_string(), Nd::I32(1))]))]);
        carry(&drop, &mut n);
        assert_eq!(n.get("Dynamic"), Some(&Nd::Map(vec![("Drop__DropTable".to_string(), s("T")), ("New".to_string(), Nd::I32(1))])));
        let mut plain: Nd = actor("Enemy_Poe", 4, vec![]);
        carry(&actor("Enemy_Keese", 4, vec![]), &mut plain);
        assert_eq!(plain, actor("Enemy_Poe", 4, vec![]));
    }

    #[test]
    fn waypoint_links_force_active_and_unread_names_are_carried_and_partners_rails_and_read_names_keep_the_kind() {
        let acts: Vec<Nd> = vec![
            actor("Enemy_Peahat_Larva_Independent", 1, vec![("Links", link(1, 50))]),
            actor("Enemy_Lizalfos", 2, vec![("Links", link(2, 3))]),
            actor("Enemy_Lizalfos", 3, vec![]),
            actor("Enemy_Beamos", 4, vec![("Links", link(4, 51))]),
            actor("Enemy_Skulltula", 5, vec![("Links", link(5, 52))]),
            actor("Enemy_Moblin", 6, vec![("Rails", link(6, 53))]),
            actor("Enemy_Dekubaba", 7, vec![("IsForceActive", Nd::Bool(true))]),
            actor("Enemy_Beamos", 8, vec![("Name", s("Beamos01"))]),
            actor("Enemy_Tektite_Red", 9, vec![("Name", s("Tektite04"))]),
            actor("Enemy_Bubble_Blue", 10, vec![("Name", s("BlueBubble_00"))]),
            actor("Enemy_Keese", 11, vec![("Odd", Nd::Bool(true))]),
            actor("DestinationAnchor", 50, vec![]),
            actor("EventRequestActor", 51, vec![]),
            actor("Obj_MovableBox_A_01", 52, vec![]),
            actor("Rail", 53, vec![]),
        ];
        let root: Nd = Nd::Map(vec![("Actors".to_string(), Nd::Arr(acts.clone()))]);
        let mut seen: Map<u64, u32> = Map::new();
        tally(&root, &mut seen);
        let mut r: Refs = Refs::default();
        r.add(&root);
        let (_, why): (Map<u64, u32>, Map<u64, W>) = held(&seen, &r, &Set::new());
        let got: Vec<Option<W>> = acts[..11].iter().map(|a| extra_why(a, &why)).collect();
        let want: Vec<Option<W>> = vec![None, Some(W::LinkEnemy), None, Some(W::LinkEvent), Some(W::LinkObject), Some(W::Rails), None, None, Some(W::NameRead), Some(W::NameFlow), Some(W::ExtraKey)];
        assert_eq!(got, want);
        assert_eq!(link_bound(&[ANCHOR, ANCHOR]), None);
        assert_eq!(link_bound(&[""]), Some(W::LinkObject));
        assert_eq!(crate::difficulty::swap::extra(&acts[0]), Some(W::ExtraKey));
    }

    #[test]
    fn every_enemy_name_a_logic_module_holds_is_in_a_read_list_or_named_as_another_maps() {
        use crate::byml::Byml as By;
        use crate::difficulty::extras::{files, EXT, SKIP_DIR};
        use crate::romfs::Romfs as Rf;
        use std::path::PathBuf as PB;
        let Some(root) = std::env::var_os("OOTRR_ROMFS").map(PB::from).filter(|p| p.is_dir()) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Rf = Rf::open(&root).unwrap();
        let mut names: Set<String> = Set::new();
        let mut who: Map<String, String> = Map::new();
        for f in files(&rf).unwrap().into_iter().filter(|f| f.ends_with(EXT) && f.starts_with("Banc/") && !f.starts_with(SKIP_DIR)) {
            let y: By = rf.read_byml(&f).unwrap();
            for a in y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter(|a| crate::difficulty::swap_fit::source(gy(a)).is_ok()) {
                if let Some(n) = a.get("Name").and_then(|n| n.as_str()) {
                    names.insert(n.to_string());
                    who.insert(n.to_string(), format!("{} {}", f, gy(a)));
                }
            }
        }
        let mut found: Set<String> = Set::new();
        for p in std::fs::read_dir(root.join("Logic")).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()) {
            let b: Vec<u8> = std::fs::read(p).unwrap();
            let t: String = String::from_utf8_lossy(&b).into_owned();
            for n in names.iter().filter(|n| t.contains(n.as_str())) {
                found.insert(n.clone());
            }
        }
        let listed: Set<&str> = NAMES_LOGIC.iter().chain(NAMES_FLOW.iter()).chain(NAMES_ELSEWHERE.iter()).copied().collect();
        let mut odd: Vec<&String> = found.iter().filter(|n| !listed.contains(n.as_str())).collect();
        odd.sort();
        let odd: Vec<String> = odd.into_iter().map(|n| format!("{n} ({})", who.get(n).map(|s| s.as_str()).unwrap_or(""))).collect();
        assert!(odd.is_empty(), "enemy names a logic module holds but no list names: {odd:?}");
        assert!(NAMES_LOGIC.iter().chain(NAMES_ELSEWHERE.iter()).all(|n| found.contains(*n)), "{found:?}");
        eprintln!("{} enemy names, {} held by a logic module", names.len(), found.len());
    }

    #[test]
    fn no_all_swap_or_kill_room_change_touches_an_enemy_an_event_flow_binds_by_name() {
        use crate::bfevfl::Bf;
        use crate::difficulty::{gate_plan as gp, swap as sp, swap_fit as sf};
        use crate::romfs::Romfs as Rf;
        use std::collections::BTreeSet as BS;
        use std::path::PathBuf as PB;
        let Some(root) = std::env::var_os("OOTRR_ROMFS").map(PB::from).filter(|p| p.is_dir()) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Rf = Rf::open(&root).unwrap();
        let mut bound: Map<(String, String), BS<String>> = Map::new();
        let mut flows: usize = 0;
        for f in rf.list("Event/EventFlow").unwrap().into_iter().filter(|f| f.ends_with(".bfevfl.zs")) {
            let b: Bf = Bf::parse(&rf.read_zs(&f).unwrap()).unwrap();
            flows += 1;
            for a in b.flows.iter().flat_map(|x| x.actors.iter()).filter(|a| a.name.starts_with(ENEMY) && !a.sub.is_empty()) {
                bound.entry((a.name.clone(), a.sub.clone())).or_default().insert(f.rsplit('/').next().unwrap_or(&f).to_string());
            }
        }
        assert!(flows > 500, "{flows} flows");
        let none = |_p: &str| -> Option<Vec<u8>> { None };
        let sc: sp::Scan = sp::scan(&mut rf, &none, sp::Mode::All).unwrap();
        let mut held: Map<u64, String> = Map::new();
        let mut missing: BS<String> = BS::new();
        for (map, acts) in &sc.vans {
            for a in acts.iter().filter(|a| sf::source(gy(a)).is_ok()) {
                let (Some(h), Some(n)) = (hof(a), a.get("Name").and_then(|n| n.as_str())) else {
                    continue;
                };
                let Some(by) = bound.get(&(gy(a).to_string(), n.to_string())) else {
                    continue;
                };
                held.insert(h, format!("{map} {h:016x} {} {n}: {}", gy(a), by.iter().cloned().collect::<Vec<String>>().join(", ")));
                let w: Option<W> = extra_why(a, &Map::new());
                if w != Some(W::NameFlow) && w != Some(W::NameRead) {
                    missing.insert(format!("{n} ({map} {}, now {w:?})", gy(a)));
                }
            }
        }
        assert!(missing.is_empty(), "enemies an event flow binds by name that NAMES_FLOW leaves out: {missing:?}");
        let mut lines: Vec<&String> = held.values().collect();
        lines.sort();
        eprintln!("{flows} flows; {} placed enemies of a changeable kind bound by name:\n{}", held.len(), lines.iter().map(|s| s.as_str()).collect::<Vec<&str>>().join("\n"));
        assert!(held.len() >= 19);
        let mut planned: usize = 0;
        for g in crate::difficulty::gate_data::catalog().unwrap().iter() {
            for f in g.foes.iter().filter(|f| gp::changeable(g, f)) {
                planned += 1;
                assert!(!held.contains_key(&f.hash), "the kill-room plan may change {}", held[&f.hash]);
            }
        }
        eprintln!("{planned} catalog foes the kill-room plan may change, none of them held");
        assert_eq!(planned, 20);
        let (mut swaps, mut rooms): (usize, usize) = (0, 0);
        for i in 0..3 {
            let seed: String = format!("flow-names-{i}");
            for c in gp::plan_for(&seed, sp::Mode::All).unwrap() {
                rooms += 1;
                assert!(!held.contains_key(&c.hash), "seed {seed}: kill room changes {}", held[&c.hash]);
            }
            for (_, ws) in sp::made_as(&mut rf, &none, &seed, sp::ALL_SHARE, sp::Mode::All).unwrap() {
                for w in ws {
                    swaps += 1;
                    assert!(!held.contains_key(&w.hash), "seed {seed}: {} became {}", held[&w.hash], w.to);
                }
            }
        }
        eprintln!("over 3 All seeds: {swaps} swaps and {rooms} kill-room changes, none of them bound by name");
        assert!(swaps > 300);
    }

    fn keys(a: &Nd, f: &dyn Fn(&str) -> bool) -> Vec<(String, Nd)> {
        match a.get("Dynamic") {
            Some(Nd::Map(m)) => m.iter().filter(|e| f(&e.0)).cloned().collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn mode_all_swaps_no_waited_kill_room_foe_and_nothing_an_event_or_game_data_names() {
        use crate::byml::Byml as By;
        use crate::difficulty::{gate_data as gd, gate_plan as gp, swap as sp};
        use crate::romfs::Romfs as Rf;
        use std::path::PathBuf as PB;
        let Some(root) = std::env::var_os("OOTRR_ROMFS").map(PB::from).filter(|p| p.is_dir()) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Rf = Rf::open(&root).unwrap();
        let none = |_p: &str| -> Option<Vec<u8>> { None };
        let wait: Set<u64> = waited(&gd::catalog().unwrap());
        let old: sp::Scan = sp::scan(&mut rf, &none, sp::Mode::Logic).unwrap();
        let van: Map<u64, Nd> = old.vans.values().flatten().filter_map(|a| hof(a).map(|h| (h, a.clone()))).collect();
        let (mut swaps, mut freed, mut drops): (usize, usize, usize) = (0, 0, 0);
        for i in 0..2 {
            let seed: String = format!("all-refs-{i}");
            let gate: Set<u64> = gp::plan_for(&seed, sp::Mode::All).unwrap().into_iter().map(|c| c.hash).collect();
            for (o, ws) in sp::made_as(&mut rf, &none, &seed, sp::ALL_SHARE, sp::Mode::All).unwrap() {
                let now: By = By::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                let acts: Map<u64, &Nd> = now.root.get("Actors").unwrap().as_arr().unwrap().iter().filter_map(|a| hof(a).map(|h| (h, a))).collect();
                for w in ws {
                    let (p, q): (&Nd, &Nd) = (&van[&w.hash], acts[&w.hash]);
                    assert!(!wait.contains(&w.hash) && !gate.contains(&w.hash), "{} {:x} {} is a kill-room foe", w.map, w.hash, w.from);
                    assert!(keys(p, &|k| k.contains(EVENT_KEY) || k.contains(DATA_KEY)).is_empty(), "{} {:x} {} carries an event or game data key", w.map, w.hash, w.from);
                    for k in ["Hash", "Phive", "SRTHash", "Links", "Name", "Rails"] {
                        assert_eq!(p.get(k), q.get(k), "{} {:x}: {k}", w.map, w.hash);
                    }
                    let d: Vec<(String, Nd)> = keys(p, &|k| k.contains(DROP_KEY));
                    let e: Vec<(String, Nd)> = keys(q, &|k| k.contains(DROP_KEY));
                    assert!(d.iter().all(|x| e.contains(x)), "{} {:x}: drop keys {d:?} became {e:?}", w.map, w.hash);
                    swaps += 1;
                    freed += usize::from(old.seen.get(&w.hash) != Some(&OWN));
                    drops += usize::from(!d.is_empty());
                }
            }
        }
        eprintln!("{swaps} swaps in mode All, {freed} referenced only by streaming lists or groups that wait on nothing, {drops} with their drop keys carried");
        assert!(swaps > 250, "{swaps} {freed}");
    }
}
