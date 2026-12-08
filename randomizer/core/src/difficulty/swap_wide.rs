use std::collections::{BTreeMap as Tree, BTreeSet as BS, HashMap as Map};
use std::sync::OnceLock as Once;

use crate::byml::Node as Nd;
use crate::difficulty::enemy_data::{self as ed, Data, Link, Placement};
use crate::difficulty::extras::OWN;
use crate::difficulty::gate_data::{self, Gate, Rule};
use crate::difficulty::gate_kills as gk;
use crate::difficulty::horde::{self, Class, Kind};
use crate::difficulty::swap_fit::{self as sf, Table};
use crate::difficulty::swap_plando::Entry;
use crate::difficulty::swap_plando_old as sp;
use crate::difficulty::swap_plando_stage as ps;
use crate::difficulty::swap_why::Why as W;
use crate::error::{Error as E, Res};
use crate::romfs::Romfs as Rf;

pub const EVERY: &str = crate::difficulty::swap_mix::EVERY;
pub const LINKED_WHY: &str = "needs its linked parts, not carried yet";
pub const BOOMERANG_WHY: &str = "dies only to the Boomerang, so it may block an adult's way, out until seen in a game";
pub const NOTE: &str = "Enemy randomizer (every enemy): as All kinds, and at each enemy All kinds may change that no kill room or counter waits on, every kind marked can_be_placed in data/enemy_kinds.json that the enemy data says fits the spot and that enemy plando could place there without forcing a rule can be drawn too. Those kinds are copied from a placement of their own in the game files: an unlinked one, or a linked one without its links when data/enemy_kinds.json says those links only matter at the game's own spot. Rooms that open on kills and enemies a counter counts keep the All kinds choices, so the item logic is the same as All kinds. Where the child must beat enemies with the Kokiri Sword alone, a kind is added only when its kill rule in the logic is one the kill rooms count as beaten by that sword, and timed rooms get none. Experimental, untested in the game.";

pub const DEATH_READS: &[&str] = &["Dead", "IsDeadPerforming", "Logic_Alive", "IsDelete"];

pub fn waited(p: &Placement) -> bool {
    p.attachments.iter().any(|a| a.reads.iter().any(|r| DEATH_READS.contains(&r.as_str())))
}

pub const TESTED_COVERS: &[W] = &[W::RefLink, W::RefEvent, W::NameFlow, W::NameRead, W::ExtraKey];
pub const PARTNER: &str = "Enemy_";
pub const HELD_LINKERS: &[&str] = &["Event", "Scrub", "Manager", "Npc_", "Obj_EnemyCounter", "System", "Enemy_DeadHand"];

pub fn lifts(w: W, linkers: &[String]) -> bool {
    match w {
        W::RefLink => !linkers.is_empty() && linkers.iter().all(|l| !l.starts_with(PARTNER) && !HELD_LINKERS.iter().any(|x| l.contains(x))),
        _ => false,
    }
}

pub fn presence(every: &[Nd]) -> Map<u64, BS<String>> {
    let mut m: Map<u64, BS<String>> = Map::new();
    for a in every {
        let f: Option<&str> = a.get("Presence").and_then(|p| p.get("FlagName")).and_then(|f| f.as_str());
        if let (Some(h), Some(f)) = (crate::placement::hash_of(a), f) {
            m.entry(h).or_default().insert(f.to_string());
        }
    }
    m
}

pub fn generic(g: &str) -> bool {
    ps::target(g).is_none()
}

pub fn kinds() -> Res<&'static [Kind]> {
    static K: Once<Result<Vec<Kind>, String>> = Once::new();
    let made = || -> Result<Vec<Kind>, String> {
        let d: &'static Data = ed::data().map_err(|e| e.to_string())?;
        Ok(d.placeable().into_iter().filter(|k| generic(&k.id) && k.id != horde::wake_kind()).map(|k| Kind { gyaml: k.id.as_str(), class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false }).collect())
    };
    match K.get_or_init(made) {
        Ok(v) => Ok(v),
        Err(e) => Err(E::Msg(e.clone())),
    }
}

pub fn kill_kinds() -> Res<Vec<Kind>> {
    let d: &'static Data = ed::data()?;
    let pool: Vec<&str> = gk::pool_in(true);
    Ok(d.placeable().into_iter().filter(|k| !pool.contains(&k.id.as_str()) && k.id != horde::wake_kind()).map(|k| ps::target(&k.id).filter(|t| t.gyaml == k.id).unwrap_or(Kind { gyaml: k.id.as_str(), class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false })).collect())
}

pub struct Wide {
    pub kinds: Vec<&'static Kind>,
    pub shapes: Tree<&'static str, Vec<(String, Nd)>>,
    at: Map<u64, Vec<&'static Placement>>,
    watched: BS<&'static str>,
    names: Map<u64, String>,
    foes: BS<u64>,
    table: Table,
    gates: Vec<Gate>,
    rules: Vec<Rule>,
    data: &'static Data,
    presence: Map<u64, BS<String>>,
    pub lifted: BS<u64>,
}

impl Wide {
    pub fn plan() -> Res<Wide> {
        let d: &'static Data = ed::data()?;
        let mut at: Map<u64, Vec<&'static Placement>> = Map::new();
        for p in d.placements.iter().filter(|p| p.scope != ed::Scope::DreamWorld) {
            if let Some(h) = p.hash {
                at.entry(h).or_default().push(p);
            }
        }
        let watched: BS<&'static str> = d.gates.values().filter(|g| g.is_gate).flat_map(|g| g.watches.iter().map(|w| w.placement.as_str())).collect();
        let table: Table = sf::table()?;
        let names: Map<u64, String> = table.spots.keys().map(|(m, h)| (*h, m.clone())).collect();
        let gates: Vec<Gate> = gate_data::catalog()?;
        let foes: BS<u64> = gates.iter().flat_map(|g| g.foes.iter().map(|f| f.hash)).collect();
        Ok(Wide { kinds: kinds()?.iter().collect(), shapes: Tree::new(), at, watched, names, foes, table, gates, rules: gate_data::rules()?, data: d, presence: Map::new(), lifted: BS::new() })
    }

    pub fn built(rf: &Rf, every: &[Nd], seen: &Map<u64, u32>) -> Res<Wide> {
        let mut w: Wide = Wide::plan()?;
        w.presence = presence(every);
        let mut keep: Vec<&'static Kind> = Vec::new();
        for k in kinds()? {
            if !rf.has(&ps::pack(crate::difficulty::copies::origin(k.gyaml)))? {
                continue;
            }
            let Some((s, d)) = ps::donor_for(every, seen, k.gyaml) else {
                continue;
            };
            if ps::blocked(d, k.gyaml) {
                continue;
            }
            w.shapes.insert(k.gyaml, s);
            keep.push(k);
        }
        w.kinds = keep;
        Ok(w)
    }

    pub fn open(&self, h: u64) -> Option<&[&'static Placement]> {
        let v: &Vec<&'static Placement> = self.at.get(&h)?;
        (!self.foes.contains(&h) && v.iter().all(|p| !self.shut(p))).then_some(v.as_slice())
    }

    pub fn shut(&self, p: &Placement) -> bool {
        self.watched.contains(p.id.as_str()) || p.attachments.iter().any(|a| a.link == Link::Counter || (a.link == Link::Gate && self.data.is_gate(&a.target)))
    }

    pub fn lift(&mut self, seen: &Map<u64, u32>, held: &Map<u64, W>, links: &Map<u64, Vec<String>>) -> (Map<u64, u32>, Map<u64, W>) {
        let (mut s, mut h): (Map<u64, u32>, Map<u64, W>) = (seen.clone(), held.clone());
        for (k, w) in held {
            let Some(at) = self.at.get(k) else {
                continue;
            };
            let managed: bool = at.iter().any(|p| HELD_LINKERS.iter().any(|x| p.kind.contains(x)));
            if self.foes.contains(k) || managed || at.iter().any(|p| self.shut(p)) || !lifts(*w, links.get(k).map(|v| v.as_slice()).unwrap_or(&[])) {
                continue;
            }
            h.remove(k);
            if *w == W::RefLink {
                s.insert(*k, OWN);
            }
            self.lifted.insert(*k);
        }
        let todo: Vec<u64> = held.keys().filter(|k| h.contains_key(k)).copied().collect();
        for k in &todo {
            let Some(at) = self.at.get(k) else {
                continue;
            };
            let managed: bool = at.iter().any(|p| HELD_LINKERS.iter().any(|x| p.kind.contains(x)));
            if !TESTED_COVERS.contains(&held[k]) || !self.data.tested(*k) || self.foes.contains(k) || managed || at.iter().any(|p| self.shut(p)) {
                continue;
            }
            h.insert(*k, W::Tested);
            s.insert(*k, OWN);
            self.lifted.insert(*k);
        }
        (s, h)
    }

    pub fn stands(&self, k: &ed::Kind, p: &Placement) -> Result<(), String> {
        if p.swap_test.is_some() && !p.attachments.iter().any(|a| a.link == Link::FlowName) {
            return ed::reads_met(k, p);
        }
        let flags: Option<&BS<String>> = p.hash.and_then(|h| self.presence.get(&h));
        ed::stands_in_with(k, p, &|f: &str| flags.is_some_and(|s| s.contains(f)))
    }

    pub fn allows(&self, h: u64, g: &str) -> bool {
        let (Some(at), Some(k)) = (self.at.get(&h), self.data.kind(g)) else {
            return !self.lifted.contains(&h);
        };
        if self.lifted.contains(&h) {
            at.iter().all(|p| !self.shut(p) && self.stands(k, p).is_ok())
        } else {
            at.iter().all(|p| ed::reads_met(k, p).is_ok())
        }
    }

    pub fn spot(&self, map: &str, h: u64) -> Option<&sf::Spot> {
        self.table.spot(map, h).or_else(|| self.names.get(&h).and_then(|m| self.table.spot(m, h)))
    }

    pub fn cands(&self, map: &str, h: u64) -> Vec<&'static Kind> {
        let Some(at) = self.open(h) else {
            return Vec::new();
        };
        let Some(s) = self.spot(map, h) else {
            return Vec::new();
        };
        self.kinds.iter().copied().filter(|k| self.takes(k.gyaml, at, s)).collect()
    }

    fn takes(&self, g: &str, at: &[&Placement], s: &sf::Spot) -> bool {
        let Some(k) = self.data.kind(g) else {
            return false;
        };
        if !at.iter().all(|p| ed::fits(k, p) && self.stands(k, p).is_ok()) {
            return false;
        }
        let e: Entry = Entry { map: Some(s.map.clone()), hash: s.hash, kind: g.to_string(), at: None, yaw: None };
        let (ws, out): (Vec<W>, Vec<String>) = sp::whys(&self.table, &self.gates, &self.rules, &e, s, true);
        ws.is_empty() && out.is_empty()
    }

    pub fn fits_foe(&self, map: &str, h: u64, g: &str) -> bool {
        let (Some(at), Some(s), Some(k)) = (self.at.get(&h), self.spot(map, h), self.data.kind(g)) else {
            return false;
        };
        if !at.iter().all(|p| ed::fits(k, p) && self.stands(k, p).is_ok()) {
            return false;
        }
        let e: Entry = Entry { map: Some(s.map.clone()), hash: s.hash, kind: g.to_string(), at: None, yaw: None };
        let (ws, out): (Vec<W>, Vec<String>) = sp::spot_whys(&self.table, &e, s, true);
        ws.iter().all(|w| *w == W::Miniboss) && out.is_empty()
    }

    pub fn sword(&self, g: &str) -> bool {
        self.data.kind(g).is_some_and(|k| k.dies_by.sword == Some(true))
    }

    pub fn shape(&self, g: &str) -> Option<&Vec<(String, Nd)>> {
        self.shapes.get(g)
    }

    pub fn has(&self, g: &str) -> bool {
        self.shapes.contains_key(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::gate_plan as gp;
    use crate::difficulty::swap as sw;
    use crate::difficulty::swap_mix::{Deal, Mix, MIXES};
    use crate::rng::Rng;

    fn shut(w: &Wide, p: &Placement) -> bool {
        p.hash.is_some_and(|h| w.foes.contains(&h)) || w.shut(p)
    }

    fn own(p: &Placement) -> bool {
        own_in(&Map::new(), p)
    }

    fn own_in(presence: &Map<u64, BS<String>>, p: &Placement) -> bool {
        let shown = |f: &str| -> bool { p.hash.and_then(|h| presence.get(&h)).is_some_and(|s| s.contains(f)) };
        p.swap_test.is_none() && p.attachments.iter().any(|a| a.link == Link::FlowName || (a.reads.is_empty() && !a.target.contains('/') && (a.link == Link::Event || (a.link == Link::SaveFlag && !shown(&a.target)))))
    }

    #[test]
    fn a_placement_whose_attachments_read_its_death_takes_only_wide_kinds_that_give_every_read() {
        let w: Wide = Wide::plan().unwrap();
        let d: &Data = ed::data().unwrap();
        let (mut waits, mut opened, mut opened_enemy, mut pairs): (usize, usize, usize, usize) = (0, 0, 0, 0);
        let mut why: Tree<String, usize> = Tree::new();
        for p in d.placements.iter().filter(|p| p.hash.is_some() && p.scope != ed::Scope::DreamWorld) {
            let c: Vec<&Kind> = w.cands(&p.map, p.hash.unwrap());
            for k in &c {
                let kd: &ed::Kind = d.kind(k.gyaml).unwrap();
                assert!(p.swap_test.is_some() || ed::stands_in(kd, p).is_ok(), "{} {} took {}: {:?}", p.map, p.id, k.gyaml, ed::stands_in(kd, p));
                let has: &[String] = kd.outputs.as_deref().unwrap_or(&[]);
                assert!(p.attachments.iter().filter(|a| matches!(a.link, Link::Event | Link::SaveFlag | Link::ActorLink)).all(|a| a.reads.iter().all(|r| has.contains(r))), "{} {} {}", p.map, p.id, k.gyaml);
                assert!(!own(p), "{} {} has a flow name or an own key and took {}", p.map, p.id, k.gyaml);
            }
            if !waited(p) || shut(&w, p) {
                continue;
            }
            waits += 1;
            pairs += c.len();
            opened += usize::from(!c.is_empty());
            opened_enemy += usize::from(!c.is_empty() && p.scope == ed::Scope::Enemy);
            if c.is_empty() {
                let r: String = w.kinds.iter().find_map(|k| d.kind(k.gyaml).and_then(|kd| ed::stands_in(kd, p).err())).map(|e| e.split(": ").last().unwrap_or("").to_string()).unwrap_or_else(|| "a spot or plando rule".to_string());
                *why.entry(r).or_insert(0) += 1;
            }
        }
        println!("WIDE DEATH READS {waits} placements outside kill rooms read a death; {opened} take a wide kind ({opened_enemy} in the enemy scope), {pairs} pairs; the rest by first reason: {why:?}");
        assert!(opened_enemy > 0);
        let p: &Placement = d.placements.iter().find(|p| p.kind.starts_with("Enemy_Wolfos") && p.attachments.iter().any(|a| a.target.contains("Room_00_Prefab_6f65"))).unwrap();
        let c: Vec<&str> = w.cands(&p.map, p.hash.unwrap()).iter().map(|k| k.gyaml).collect();
        println!("WIDE DEATH READS pinned {} {} {} takes {c:?}", p.map, p.id, p.kind);
        assert!(waited(p) && !w.shut(p));
        assert!(c.iter().all(|g| ed::stands_in(d.kind(g).unwrap(), p).is_ok()));
    }

    #[test]
    fn stands_in_refuses_a_flow_name_an_own_key_and_a_missing_read_and_takes_a_presence_flag() {
        let d: &Data = ed::data().unwrap();
        let keese: &ed::Kind = d.kind("Enemy_Keese").unwrap();
        let base: &Placement = d.placements.iter().find(|p| p.attachments.is_empty()).unwrap();
        let with = |a: ed::Attachment| -> Placement { Placement { attachments: vec![a], ..base.clone() } };
        let att = |l: Link, t: &str, r: &[&str]| -> ed::Attachment { ed::Attachment { link: l, target: t.to_string(), reads: r.iter().map(|s| s.to_string()).collect() } };
        assert!(ed::stands_in(keese, base).is_ok());
        assert!(ed::stands_in(keese, &with(att(Link::FlowName, "SomeFlow", &[]))).is_err());
        assert!(ed::stands_in(keese, &with(att(Link::Event, "Enemy_Wallmaster_ReturnToEntrance_X", &[]))).is_err());
        assert!(ed::stands_in(keese, &with(att(Link::Event, "Map/Map_Prefab_1", &[]))).is_ok());
        assert!(ed::stands_in(keese, &with(att(Link::Event, "Map_WipedOut", &["Dead"]))).is_ok());
        assert!(ed::stands_in(keese, &with(att(Link::SaveFlag, "Some_Flag", &["IsDeadNotDelay"]))).is_err());
        assert!(ed::stands_in(keese, &with(att(Link::SaveFlag, "Some_Flag", &["IsDelete"]))).is_err());
        assert!(ed::stands_in(d.kind("Enemy_Guay_Fixed").unwrap(), &with(att(Link::SaveFlag, "Some_Flag", &["IsDelete"]))).is_ok());
        let flag: Placement = with(att(Link::SaveFlag, "Presence_Flag", &[]));
        assert!(ed::stands_in(keese, &flag).is_err());
        assert!(ed::stands_in_with(keese, &flag, &|f: &str| f == "Presence_Flag").is_ok());
        assert!(ed::stands_in(keese, &with(att(Link::ActorLink, "0123", &[]))).is_ok());
        assert!(ed::stands_in(keese, &with(att(Link::Gate, "Map/Map_Prefab_1", &["IsWaitState"]))).is_ok());
        let l = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert!(lifts(W::RefLink, &l(&["Obj_Switch_A"])));
        for held in ["Enemy_Lizalfos", "Enemy_CrazyFloorTile", "Enemy_DeadHand", "FieldAndDungeonEntranceEventRequestActor", "EventProxyRequestActor", "SupplyItemResetSystemActor", "Enemy_Scrub_Mad_Leaf", "Npc_Hylia", "Obj_EnemyCounter"] {
            assert!(!lifts(W::RefLink, &l(&["Obj_Switch_A", held])), "{held}");
        }
        assert!(!lifts(W::RefLink, &[]) && !lifts(W::LinkEnemy, &[]) && !lifts(W::LinkObject, &[]) && !lifts(W::Rails, &[]) && !lifts(W::RefEvent, &[]) && !lifts(W::TiedGameData, &[]));
    }

    #[test]
    fn no_enemy_hash_sits_under_two_maps() {
        let d: &Data = ed::data().unwrap();
        let mut maps: Map<u64, BS<&str>> = Map::new();
        for p in d.placements.iter().filter(|p| p.scope == ed::Scope::Enemy) {
            if let Some(h) = p.hash {
                maps.entry(h).or_default().insert(p.map.as_str());
            }
        }
        let two: Vec<(&u64, &BS<&str>)> = maps.iter().filter(|x| x.1.len() > 1).collect();
        println!("WIDE HASHES {} enemy hashes, {} under two maps", maps.len(), two.len());
        assert!(two.is_empty(), "{two:?}");
    }

    #[test]
    fn no_gate_watched_or_counted_placement_gets_a_wide_kind_and_every_wide_kind_fits() {
        let w: Wide = Wide::plan().unwrap();
        let d: &Data = ed::data().unwrap();
        let (mut open, mut with, mut pairs, mut linked): (usize, usize, usize, usize) = (0, 0, 0, 0);
        for p in d.placements.iter().filter(|p| p.hash.is_some() && p.scope != ed::Scope::DreamWorld) {
            let c: Vec<&Kind> = w.cands(&p.map, p.hash.unwrap());
            if shut(&w, p) {
                assert!(c.is_empty(), "{} {} gets {c:?}", p.map, p.id);
                continue;
            }
            open += 1;
            with += usize::from(!c.is_empty());
            linked += usize::from(!c.is_empty() && !p.attachments.is_empty());
            pairs += c.len();
            for k in &c {
                assert!(d.fits(k.gyaml, &p.id), "{} {} {}", p.map, p.id, k.gyaml);
                assert!(!k.gyaml.contains("IronKnuckle") || crate::difficulty::knuckles::base_of(k.gyaml).is_some(), "{}", k.gyaml);
                assert!(d.can_be_placed(k.gyaml) && generic(k.gyaml), "{}", k.gyaml);
            }
        }
        println!("WIDE PLAN kinds {} open placements {open} with a wide kind {with} (with links {linked}) pairs {pairs}", w.kinds.len());
        assert!(with > 0 && linked > 0 && !w.kinds.is_empty());
    }

    #[test]
    fn a_spot_near_an_arrival_or_beside_a_big_enemy_gets_no_new_big_wide_kind() {
        use crate::difficulty::swap_any::{self as sa, Site};
        let w: Wide = Wide::plan().unwrap();
        let d: &Data = ed::data().unwrap();
        let src: &Kind = horde::KINDS.iter().find(|k| !horde::big(k.gyaml) && !horde::percher(k.gyaml)).unwrap();
        let g: sw::Guard = sw::Guard::default();
        let (p, c): (&Placement, Vec<&Kind>) = d.placements.iter().filter(|p| p.hash.is_some() && p.scope == ed::Scope::Enemy).map(|p| (p, w.cands(&p.map, p.hash.unwrap()))).find(|(_, c)| c.iter().any(|k| horde::big(k.gyaml)) && c.iter().any(|k| !horde::big(k.gyaml) && !horde::percher(k.gyaml))).unwrap();
        let h: u64 = p.hash.unwrap();
        let at: [f32; 3] = [p.pos[0] as f32, p.pos[1] as f32, p.pos[2] as f32];
        let a: Nd = Nd::Map(vec![("Hash".to_string(), Nd::U64(h)), ("Translate".to_string(), Nd::Arr(at.iter().map(|v| Nd::F32(*v)).collect()))]);
        let open: Site = Site::default();
        let got: Vec<(&Kind, sa::Fit)> = sa::wide_of(&p.map, &a, h, src, &g, &open, &[], Some(&w));
        println!("WIDE FIXTURE {} {}: {} of {} candidates on an open spot", p.map, p.id, got.len(), c.len());
        assert!(got.iter().any(|x| horde::big(x.0.gyaml) && x.1.big));
        assert!(got.iter().all(|x| !horde::percher(x.0.gyaml) && x.1.big == horde::big(x.0.gyaml)));
        let calm: Site = Site { arrivals: vec![at], ..Site::default() };
        assert!(sa::wide_of(&p.map, &a, h, src, &g, &calm, &[], Some(&w)).is_empty());
        let crowded: Site = Site { bigs: vec![at], ..Site::default() };
        let near: Vec<(&Kind, sa::Fit)> = sa::wide_of(&p.map, &a, h, src, &g, &crowded, &[], Some(&w));
        assert!(!near.is_empty() && near.iter().all(|x| !horde::big(x.0.gyaml)));
        assert!(sa::wide_of(&p.map, &a, h, src, &g, &open, &[at], Some(&w)).iter().all(|x| !horde::big(x.0.gyaml)));
        let child: sw::Guard = sw::Guard { child: true, ..sw::Guard::default() };
        let young: Vec<(&Kind, sa::Fit)> = sa::wide_of(&p.map, &a, h, src, &child, &open, &[], Some(&w));
        assert!(young.len() <= got.len() && young.iter().all(|x| w.sword(x.0.gyaml)));
        assert!(young.iter().all(|x| d.kind(x.0.gyaml).is_some_and(|k| k.dies_by.sword == Some(true))));
        assert!(got.iter().filter(|x| w.sword(x.0.gyaml)).count() == young.len());
        let timed: sw::Guard = sw::Guard { timed_map: true, ..sw::Guard::default() };
        assert!(sa::wide_of(&p.map, &a, h, src, &timed, &open, &[], Some(&w)).is_empty());
    }

    #[test]
    fn a_child_guard_drops_a_wide_kind_whose_sword_boolean_is_not_true() {
        use crate::difficulty::swap_any::{self as sa, Site};
        let mut w: Wide = Wide::plan().unwrap();
        let d: &Data = ed::data().unwrap();
        assert_eq!(d.kind("Enemy_Amos").map(|k| (k.can_be_placed, k.dies_by.sword)), Some((true, Some(false))));
        let amos: &'static Kind = Box::leak(Box::new(Kind { gyaml: "Enemy_Amos", class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false }));
        w.kinds.push(amos);
        let src: &Kind = horde::KINDS.iter().find(|k| !horde::big(k.gyaml) && !horde::percher(k.gyaml)).unwrap();
        let open: Site = Site::default();
        let any: sw::Guard = sw::Guard::default();
        let child: sw::Guard = sw::Guard { child: true, ..sw::Guard::default() };
        let mut dropped: Tree<&str, usize> = Tree::new();
        for p in d.placements.iter().filter(|p| p.hash.is_some() && p.scope == ed::Scope::Enemy) {
            let h: u64 = p.hash.unwrap();
            let at: [f32; 3] = [p.pos[0] as f32, p.pos[1] as f32, p.pos[2] as f32];
            let a: Nd = Nd::Map(vec![("Hash".to_string(), Nd::U64(h)), ("Translate".to_string(), Nd::Arr(at.iter().map(|v| Nd::F32(*v)).collect()))]);
            let got: Vec<(&Kind, sa::Fit)> = sa::wide_of(&p.map, &a, h, src, &any, &open, &[], Some(&w));
            let young: Vec<(&Kind, sa::Fit)> = sa::wide_of(&p.map, &a, h, src, &child, &open, &[], Some(&w));
            for x in got.iter().filter(|x| d.kind(x.0.gyaml).is_some_and(|k| k.dies_by.sword != Some(true))) {
                assert!(!young.iter().any(|y| y.0.gyaml == x.0.gyaml), "{} {}: a child guard kept {}", p.map, p.id, x.0.gyaml);
                *dropped.entry(x.0.gyaml).or_insert(0) += 1;
            }
        }
        println!("WIDE CHILD GUARD dropped kinds {dropped:?}");
        assert!(dropped.contains_key("Enemy_Amos"), "{dropped:?}");
    }

    #[test]
    fn a_wide_kind_counts_as_sword_beaten_only_when_its_sword_boolean_is_true() {
        let w: Wide = Wide::plan().unwrap();
        let d: &Data = ed::data().unwrap();
        let mut yes: Vec<&str> = Vec::new();
        for k in &w.kinds {
            let dies: Option<bool> = d.kind(k.gyaml).and_then(|x| x.dies_by.sword);
            assert_eq!(w.sword(k.gyaml), dies == Some(true), "{}", k.gyaml);
            if w.sword(k.gyaml) {
                yes.push(k.gyaml);
            }
        }
        println!("WIDE SWORD {} of {} wide kinds: {yes:?}", yes.len(), w.kinds.len());
        assert!(!yes.is_empty() && yes.len() <= w.kinds.len());
        assert!(!w.sword("Enemy_Amos") && !w.sword("Enemy_NoSuchKind"), "a false or missing sword boolean is not sword-beaten");
        assert!(w.sword("Enemy_Wolfos") && w.sword("Enemy_Skulltula"));
        assert!(d.kind("Enemy_Amos_AlwaysRespawn").is_some_and(|k| k.dies_by.sword.is_none()) && !w.sword("Enemy_Amos_AlwaysRespawn"), "null counts as false");
    }

    fn game() -> Option<Rf> {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            eprintln!("OOTRR_ROMFS is not set: this game-file test is skipped");
            return None;
        };
        Some(Rf::open(std::path::Path::new(&root)).unwrap())
    }

    #[test]
    fn a_tested_placement_with_attachments_is_let_through_and_an_untested_one_stays_kept() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let d: &Data = ed::data().unwrap();
        let sc: sw::Scan = sw::scan(&mut rf, &none, sw::Mode::All).unwrap();
        let every: Vec<Nd> = sc.vans.values().flatten().cloned().collect();
        let mut w: Wide = Wide::built(&rf, &every, &sc.seen).unwrap();
        let held: &Map<u64, W> = sc.held.as_ref().unwrap();
        let (seen, left): (Map<u64, u32>, Map<u64, W>) = w.lift(&sc.seen, held, &sc.links);
        let (mut want, mut kept_untested, mut unfree): (usize, usize, usize) = (0, 0, 0);
        let mut tally: Tree<&str, usize> = Tree::new();
        for (h, why) in held {
            let Some(at) = w.at.get(h) else {
                continue;
            };
            let managed: bool = at.iter().any(|p| HELD_LINKERS.iter().any(|x| p.kind.contains(x)));
            let open: bool = !w.foes.contains(h) && !managed && !at.iter().any(|p| w.shut(p));
            if d.tested(*h) && open {
                *tally.entry(why.key()).or_insert(0) += 1;
                assert!(w.lifted.contains(h) == TESTED_COVERS.contains(why), "{h:016x} is tested, open and held for {}: lifted {}", why.key(), w.lifted.contains(h));
                if !TESTED_COVERS.contains(why) {
                    assert_eq!(left.get(h), Some(why));
                    continue;
                }
                want += 1;
                assert!(!left.contains_key(h) || left.get(h) == Some(&W::Tested));
                assert_eq!(seen.get(h), Some(&OWN));
                for a in every.iter().filter(|a| crate::placement::hash_of(a) == Some(*h)) {
                    let u: Option<W> = sw::unfree_in(a, &seen, Some(&left));
                    assert!(matches!(u, None | Some(W::Phive | W::NoPos)), "{h:016x} is let through but unfree_in says {u:?}");
                    unfree += 1;
                }
            } else if !d.tested(*h) && *why != W::RefLink {
                kept_untested += 1;
                assert!(!w.lifted.contains(h), "{h:016x} is untested and held for {} but lifted", why.key());
                assert_eq!(left.get(h), Some(why));
            }
        }
        println!("TESTED why tally over tested open held places: {tally:?}");
        for bad in ["not_free_counter_link", "not_free_npc_link", "not_free_scrub_link", "not_free_kill_room_group"] {
            assert!(w.lifted.iter().all(|h| held.get(h).is_none_or(|x| x.key() != bad)), "{bad} was lifted");
        }
        println!("TESTED lifted {} placements in all, {want} of them by a swap_test; {kept_untested} untested held places stay kept, {unfree} nodes checked with unfree_in", w.lifted.len());
        assert!(want > 0 && kept_untested > 0 && unfree > 0);
    }

    #[test]
    fn every_mix_in_the_every_enemy_scope_builds_and_keeps_wide_kinds_off_kill_rooms_and_counted_placements() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let d: &Data = ed::data().unwrap();
        let w: Wide = Wide::plan().unwrap();
        let foes: BS<u64> = gate_data::catalog().unwrap().iter().flat_map(|g| g.foes.iter().map(|f| f.hash)).collect();
        let sc: sw::Scan = sw::scan(&mut rf, &none, sw::Mode::All).unwrap();
        let mut guards: Map<String, sw::Guard> = Map::new();
        let scoped: usize = d.placements.iter().filter(|p| p.scope == ed::Scope::Enemy).count();
        let base: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, "wide-0", sw::Mode::All.share(), sw::Mode::All, Mix::PureRandom, false).unwrap();
        let old: BS<&str> = base.iter().flat_map(|x| x.1.iter().map(|s| s.to.as_str())).collect();
        println!("WIDE all kinds (Random, no wide bag): {} changed, {} kinds drawn", base.iter().map(|x| x.1.len()).sum::<usize>(), old.len());
        let mut total_wide: usize = 0;
        for (name, mix) in MIXES {
            let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, "wide-0", sw::Mode::All.share(), sw::Mode::All, *mix, true).unwrap();
            let swaps: Vec<&sw::Swap> = out.iter().flat_map(|x| x.1.iter()).collect();
            let mut kinds: BS<&str> = BS::new();
            let (mut wide, mut rank, mut linked): (usize, u64, usize) = (0, 0, 0);
            let mut young: Tree<&str, usize> = Tree::new();
            let mut child: usize = 0;
            let deal: Deal = Deal::new(Mix::PureRandom).unwrap();
            for s in &swaps {
                kinds.insert(s.to.as_str());
                rank += deal.rank(&s.to) as u64;
                assert!((!s.to.contains("IronKnuckle") || crate::difficulty::knuckles::base_of(&s.to).is_some()), "{name}: {} {:016x} {}", s.map, s.hash, s.to);
                if !generic(&s.to) {
                    continue;
                }
                wide += 1;
                let at: &[&Placement] = w.open(s.hash).unwrap_or_else(|| panic!("{name}: {} {:016x} took {} but is gate-watched, counted or unknown", s.map, s.hash, s.to));
                assert!(at.iter().all(|p| d.fits(&s.to, &p.id) && !shut(&w, p)), "{name}: {} {:016x} {}", s.map, s.hash, s.to);
                assert!(!foes.contains(&s.hash), "{name}: {} {:016x} is a kill-room foe and took {}", s.map, s.hash, s.to);
                linked += usize::from(at.iter().any(|p| !p.attachments.is_empty()));
                let van: &[Nd] = sc.vans.get(&s.map).map(|v| v.as_slice()).unwrap_or(&[]);
                let g: &sw::Guard = guards.entry(s.map.clone()).or_insert_with(|| sc.local(&s.map).guard);
                let a: &Nd = van.iter().find(|a| crate::placement::hash_of(a) == Some(s.hash)).unwrap();
                assert!(!g.timed(a), "{name}: {} {:016x} is in a timed room and took {}", s.map, s.hash, s.to);
                if g.blade(a) {
                    assert!(w.sword(&s.to), "{name}: {} {:016x} needs a sword-only kind and took {}", s.map, s.hash, s.to);
                    *young.entry(s.to.as_str()).or_insert(0) += 1;
                    child += usize::from(sw::child(&s.map));
                }
            }
            total_wide += wide;
            let n: usize = swaps.len();
            println!("WIDE {name}: {n} changed of {scoped} enemy placements ({:.1}%), {wide} to a wide kind ({linked} at placements with links), {} kinds drawn ({} of them wide), mean rank {:.2}", 100.0 * n as f64 / scoped as f64, kinds.len(), kinds.iter().filter(|g| generic(g)).count(), rank as f64 / n.max(1) as f64);
            println!("WIDE {name} sword-only spots: {} take a wide kind ({child} on child maps): {young:?}", young.values().sum::<usize>());
        }
        assert!(total_wide > 0);
    }

    #[test]
    fn every_change_in_the_every_scope_gives_each_read_its_attachments_wait_on_and_flow_names_and_own_keys_change_only_as_in_all_kinds() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let d: &Data = ed::data().unwrap();
        let sc: sw::Scan = sw::scan(&mut rf, &none, sw::Mode::All).unwrap();
        let every: Vec<Nd> = sc.vans.values().flatten().cloned().collect();
        let mut w: Wide = Wide::built(&rf, &every, &sc.seen).unwrap();
        let _left: (Map<u64, u32>, Map<u64, W>) = w.lift(&sc.seen, sc.held.as_ref().unwrap(), &sc.links);
        let mut lifted_by: Tree<&str, usize> = Tree::new();
        for h in &w.lifted {
            *lifted_by.entry(sc.held.as_ref().unwrap().get(h).map(|x| x.key()).unwrap_or("?")).or_insert(0) += 1;
        }
        println!("EVERY lifted {} held placements: {lifted_by:?}", w.lifted.len());
        let flagged: Vec<&Placement> = d.placements.iter().filter(|p| p.scope == ed::Scope::Enemy && p.attachments.iter().any(|a| a.link == Link::SaveFlag && a.reads.is_empty())).collect();
        let keyed: usize = flagged.iter().filter(|p| p.attachments.iter().any(|a| a.link == Link::SaveFlag && a.reads.is_empty() && !p.hash.and_then(|h| w.presence.get(&h)).is_some_and(|s| s.contains(&a.target)))).count();
        println!("EVERY enemy placements with a saved flag and no read: {}, {} with only Presence flags, {keyed} with an own key", flagged.len(), flagged.len() - keyed);
        assert!(flagged.iter().any(|p| !own_in(&w.presence, p)));
        let (mut checked, mut flows): (usize, usize) = (0, 0);
        for seed in ["wide-0", "every1"] {
            for (name, mix) in MIXES.iter().filter(|m| ["random", "even", "nightmare"].contains(&m.0)) {
                let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, seed, sw::Mode::All.share(), sw::Mode::All, *mix, true).unwrap();
                let swaps: Vec<&sw::Swap> = out.iter().flat_map(|x| x.1.iter()).collect();
                let (mut wide, mut lifted, mut attached): (usize, usize, usize) = (0, 0, 0);
                let mut kinds: BS<&str> = BS::new();
                for s in &swaps {
                    kinds.insert(s.to.as_str());
                    wide += usize::from(generic(&s.to));
                    lifted += usize::from(w.lifted.contains(&s.hash));
                    let Some(at) = w.at.get(&s.hash) else {
                        continue;
                    };
                    let Some(k) = d.kind(&s.to) else {
                        continue;
                    };
                    for p in at {
                        let read: bool = p.attachments.iter().any(|a| matches!(a.link, Link::Event | Link::SaveFlag) && !a.reads.is_empty());
                        if (read || w.lifted.contains(&s.hash)) && p.scope == ed::Scope::Enemy {
                            let what: Vec<String> = p.attachments.iter().map(|a| format!("{} {} {:?}", link_key(a.link), a.target, a.reads)).collect();
                            println!("EVERY LOOK {seed} {name} | {} | room {:?} | {:016x} | {} -> {} | lifted {} | {}", p.map, p.room, s.hash, p.kind, s.to, w.lifted.contains(&s.hash), what.join("; "));
                        }
                        checked += 1;
                        attached += usize::from(!p.attachments.is_empty());
                        assert!(ed::reads_met(k, p).is_ok(), "{seed} {name}: {} {:016x} became {}: {:?}", s.map, s.hash, s.to, ed::reads_met(k, p));
                        if own_in(&w.presence, p) {
                            flows += 1;
                            assert!(w.cands(&p.map, s.hash).is_empty() && !w.lifted.contains(&s.hash), "{seed} {name}: {} {:016x} has a flow name or own key and became {} beyond All kinds", s.map, s.hash, s.to);
                        }
                    }
                }
                println!("EVERY {seed} {name}: {} changed outside kill rooms, {wide} to a wide kind, {lifted} at lifted placements, {attached} with attachments, {} kinds drawn ({} wide)", swaps.len(), kinds.len(), kinds.iter().filter(|g| generic(g)).count());
            }
        }
        println!("EVERY checked {checked} changed placements, {flows} with a flow name or own key changed as All kinds does");
        assert!(checked > 0);
    }

    fn link_key(l: ed::Link) -> &'static str {
        ed::LINKS.iter().find(|x| x.1 == l).map(|x| x.0).unwrap_or("?")
    }

    #[test]
    fn the_every_enemy_census_says_why_each_unchanged_enemy_placement_is_kept() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let d: &Data = ed::data().unwrap();
        let c: crate::difficulty::swap_census::Census = crate::difficulty::swap_census::census(&mut rf, sw::Mode::All).unwrap();
        let mut rows: Map<u64, &crate::difficulty::swap_census::Row> = Map::new();
        let mut names: BS<(String, String)> = BS::new();
        for r in c.rows.iter().filter(|r| r.why != Some(W::DreamWorld)) {
            if let Some(h) = r.hash {
                rows.entry(h).or_insert(r);
            }
        }
        let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, "wide-0", sw::Mode::All.share(), sw::Mode::All, Mix::PureRandom, true).unwrap();
        let swapped: Map<u64, String> = out.iter().flat_map(|x| x.1.iter()).map(|s| (s.hash, s.to.clone())).collect();
        let killed: BS<u64> = gp::plan_every("wide-0", sw::Mode::All, Mix::PureRandom, true).unwrap().into_iter().map(|g| g.hash).collect();
        let sc: sw::Scan = sw::scan(&mut rf, &none, sw::Mode::All).unwrap();
        let all: Vec<Nd> = sc.vans.values().flatten().cloned().collect();
        let mut wd: Wide = Wide::built(&rf, &all, &sc.seen).unwrap();
        let _left: (Map<u64, u32>, Map<u64, W>) = wd.lift(&sc.seen, sc.held.as_ref().unwrap(), &sc.links);
        let mut table: Tree<String, (usize, Tree<&str, usize>)> = Tree::new();
        let mut scoped: usize = 0;
        for p in d.placements.iter().filter(|p| p.scope == ed::Scope::Enemy) {
            scoped += 1;
            let key: Option<u64> = p.hash;
            if let Some(r) = key.and_then(|h| rows.get(&h))
                && r.map != p.map
            {
                names.insert((p.map.clone(), r.map.clone()));
            }
            let reason: String = match &key {
                None => "no_hash".to_string(),
                Some(k) if swapped.get(k).is_some_and(|g| generic(g)) => "changed: to a wide kind".to_string(),
                Some(k) if swapped.contains_key(k) => "changed: to an All kinds kind".to_string(),
                Some(k) if killed.contains(k) => "changed: kill-room plan".to_string(),
                Some(k) => match rows.get(k) {
                    None => "not_in_census".to_string(),
                    Some(r) => match r.why {
                        Some(w) if wd.lifted.contains(k) => format!("kept: {} (its link reason lifted)", w.key()),
                        Some(w) => format!("kept: {}", w.key()),
                        None => "kept: changeable, nothing drawn".to_string(),
                    },
                },
            };
            let e: &mut (usize, Tree<&str, usize>) = table.entry(reason).or_default();
            e.0 += 1;
            let links: BS<&str> = p.attachments.iter().map(|a| link_key(a.link)).collect();
            if links.is_empty() {
                *e.1.entry("none").or_insert(0) += 1;
            }
            for l in links {
                *e.1.entry(l).or_insert(0) += 1;
            }
        }
        let cols: Vec<&str> = std::iter::once("none").chain(ed::LINKS.iter().map(|x| x.0)).collect();
        let mut v: Vec<(&String, &(usize, Tree<&str, usize>))> = table.iter().collect();
        v.sort_by(|x, y| x.0.starts_with("kept").cmp(&y.0.starts_with("kept")).then(y.1.0.cmp(&x.1.0)).then(x.0.cmp(y.0)));
        println!("CENSUS | Reason | Count | {} |", cols.join(" | "));
        for (r, (n, by)) in &v {
            let cells: Vec<String> = cols.iter().map(|k| by.get(k).copied().unwrap_or(0).to_string()).collect();
            println!("CENSUS | {r} | {n} | {} |", cells.join(" | "));
        }
        let total: usize = table.values().map(|x| x.0).sum();
        let changed: usize = table.iter().filter(|x| x.0.starts_with("changed")).map(|x| x.1.0).sum();
        println!("CENSUS total {total} of {scoped} enemy placements, changed {changed}");
        println!("CENSUS map names that differ between the data and the game files: {}: {names:?}", names.len());
        assert_eq!(total, scoped);
        assert!(changed > 0 && table.keys().any(|k| k.starts_with("kept")));
        kill_census(&mut rf);
    }

    fn kept_why(room: Result<&gp::Room, W>, g: &Gate, f: &gate_data::Foe) -> String {
        let r: &gp::Room = match room {
            Err(w) => return format!("room: {}", w.key()),
            Ok(r) => r,
        };
        if let Some(w) = gp::foe_why_every(g, f) {
            return format!("foe: {}", w.key());
        }
        if f.wide.is_empty() {
            return "no every_kind baked".to_string();
        }
        let mut by: Tree<&str, usize> = Tree::new();
        for k in &f.wide {
            match gp::wide_why(r, &f.kind, k) {
                None => return "every_kind allowed, nothing drawn".to_string(),
                Some(w) => *by.entry(w).or_insert(0) += 1,
            }
        }
        let top: (&str, usize) = by.iter().max_by_key(|x| *x.1).map(|x| (*x.0, *x.1)).unwrap_or(("?", 0));
        format!("rule: {}", top.0)
    }

    fn kill_census(rf: &mut Rf) {
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let gates: Vec<Gate> = gate_data::catalog().unwrap();
        let rules: Vec<Rule> = crate::difficulty::gate_derive::rules_for(true).unwrap();
        let mut refusals: Tree<&str, usize> = Tree::new();
        let mut wide_foes: usize = 0;
        for g in &gates {
            let Ok(r) = gp::room_every(g, &rules, true) else {
                continue;
            };
            for f in g.foes.iter().filter(|f| gp::changeable_at(g, f, true, true)) {
                wide_foes += usize::from(!f.wide.is_empty());
                for k in &f.wide {
                    *refusals.entry(gp::wide_why(&r, &f.kind, k).unwrap_or("allowed")).or_insert(0) += 1;
                }
            }
        }
        println!("KILL changeable kill-room foes with an every_kind list: {wide_foes}; (foe, kind) pairs by wide_why: {refusals:?}");
        for seed in ["wide-0", "every1"] {
            for (name, mix) in MIXES.iter().filter(|m| ["random", "even", "nightmare"].contains(&m.0)) {
                let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(rf, &none, seed, sw::Mode::All.share(), sw::Mode::All, *mix, true).unwrap();
                let swaps: usize = out.iter().map(|x| x.1.len()).sum();
                let plan: Vec<gp::Change> = gp::plan_every(seed, sw::Mode::All, *mix, true).unwrap();
                let old: Vec<gp::Change> = gp::plan_every(seed, sw::Mode::All, *mix, false).unwrap();
                let wide: Vec<&gp::Change> = plan.iter().filter(|c| crate::difficulty::gate_swap::wide(&c.to)).collect();
                let kinds: BS<&str> = plan.iter().map(|c| c.to.as_str()).collect();
                let wk: BS<&str> = wide.iter().map(|c| c.to.as_str()).collect();
                let done: BS<u64> = plan.iter().map(|c| c.hash).collect();
                let mut kept: Tree<String, usize> = Tree::new();
                let mut foes: usize = 0;
                for g in &gates {
                    let room: Result<gp::Room, W> = gp::room_every(g, &rules, true);
                    for f in &g.foes {
                        foes += 1;
                        if done.contains(&f.hash) {
                            continue;
                        }
                        *kept.entry(kept_why(room.as_ref().map_err(|w| *w), g, f)).or_insert(0) += 1;
                    }
                }
                println!("KILL {seed} {name}: changed in all {} ({swaps} outside kill rooms, {} in kill rooms of {foes} kill-room foes, {} to a wide kind, All kinds alone would change {}), {} kinds drawn in kill rooms ({} wide: {wk:?})", swaps + plan.len(), plan.len(), wide.len(), old.len(), kinds.len(), wk.len());
                for (k, n) in &kept {
                    println!("KILL {seed} {name} kept | {k} | {n} |");
                }
            }
        }
    }

    fn held_back(g: &str) -> bool {
        (["IronKnuckle", "Scrub", "Skulltula_Gold"].iter().any(|x| g.contains(x)) && crate::difficulty::knuckles::base_of(g).is_none()) || g.starts_with(crate::difficulty::swap::BOSS) || crate::difficulty::swap::not_ready(g).is_some() || sp::NEVER.contains(&g) || ed::data().unwrap().kind(g).and_then(|k| k.cannot_be_placed_reason.as_deref()) == Some(BOOMERANG_WHY)
    }

    #[test]
    fn a_kind_whose_links_matter_only_at_home_is_built_from_its_linked_donor_and_no_other_linked_kind_is() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let sc: crate::difficulty::swap::Scan = crate::difficulty::swap::scan(&mut rf, &none, crate::difficulty::swap::Mode::All).unwrap();
        let every: Vec<Nd> = sc.vans.values().flatten().cloned().collect();
        let d: &Data = ed::data().unwrap();
        let w: Wide = Wide::built(&rf, &every, &sc.seen).unwrap();
        let mut freed: Vec<&str> = Vec::new();
        for k in d.placeable().iter().filter(|k| generic(&k.id)) {
            let linked: bool = ps::donor_for(&every, &sc.seen, &k.id).and_then(|x| x.1).is_some_and(ps::linked);
            let built: bool = w.shapes.contains_key(k.id.as_str());
            assert!(!linked || d.links_not_needed(&k.id), "{} is placeable, its donor is linked and its data does not say the links are not needed", k.id);
            if linked {
                assert!(built, "{} says its links are not needed but the wide draw skips it", k.id);
                freed.push(&k.id);
            }
        }
        for k in d.kinds.values().filter(|k| !k.can_be_placed) {
            assert!(k.links_not_needed.is_none(), "{} is not placeable but says its links are not needed", k.id);
        }
        freed.sort();
        println!("FREED {} {freed:?}", freed.len());
        assert_eq!(freed, ["Enemy_Bari", "Enemy_Moblin", "Enemy_Moblin_Club", "Enemy_Peahat_Larva_Independent", "Enemy_Stalfos_AlwaysRespawn", "Enemy_Stalfos_Weak", "Enemy_Stinger_UnderWater"]);
    }

    #[test]
    fn the_bag_holds_every_kind_plando_can_place_except_the_held_back_and_the_linked() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let sc: crate::difficulty::swap::Scan = crate::difficulty::swap::scan(&mut rf, &none, crate::difficulty::swap::Mode::All).unwrap();
        let every: Vec<Nd> = sc.vans.values().flatten().cloned().collect();
        let pool: crate::difficulty::swap::Pool = crate::difficulty::swap::Pool { here: Tree::new(), all: sc.all.clone() };
        let t: Table = sf::table().unwrap();
        let d: &Data = ed::data().unwrap();
        let mut want: Vec<String> = Vec::new();
        let mut linked: Vec<String> = Vec::new();
        for g in sp::kinds(&t) {
            let built: bool = if generic(&g) { rf.has(&ps::pack(crate::difficulty::copies::origin(&g))).unwrap() && ps::donor_for(&every, &sc.seen, &g).is_some() } else { ps::target(&g).and_then(|k| ps::shape_in(&pool, &every, &sc.seen, k.gyaml)).is_some() };
            if !sp::placeable(&t, &g) || !built || held_back(&g) {
                continue;
            }
            if ps::copied_linked(&pool, &every, &sc.seen, &g) && !d.links_not_needed(&g) {
                println!("BAG {g} LINKED");
                linked.push(g);
            } else {
                println!("BAG {g} IN");
                want.push(g);
            }
        }
        let have: Vec<String> = d.placeable().iter().map(|k| k.id.clone()).collect();
        let extra: Vec<&String> = have.iter().filter(|g| !want.contains(g)).collect();
        let missing: Vec<&String> = want.iter().filter(|g| !have.contains(g)).collect();
        println!("BAG COUNT in {} linked {} plando kinds {} extra {extra:?} missing {missing:?}", have.len(), linked.len(), sp::kinds(&t).len());
        assert!(extra.is_empty(), "the bag holds kinds plando cannot place, or that stay held back: {extra:?}");
        for g in &linked {
            assert!(!d.can_be_placed(g), "{g}");
        }
        for g in &missing {
            assert!(d.kind(g).is_some_and(|k| !k.can_be_placed && k.cannot_be_placed_reason.is_some()), "{g}");
        }
        for g in &have {
            assert!(!held_back(g), "{g}");
        }
    }

    #[test]
    fn in_every_dark_link_is_drawn_at_most_once_a_room_in_every_mix() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let dl: &str = crate::difficulty::darklink::CLASS;
        let cap: u32 = ed::data().unwrap().kind(dl).and_then(|k| k.max_per_room).unwrap();
        let sc: sw::Scan = sw::scan(&mut rf, &none, sw::Mode::All).unwrap();
        let mut where_: Tree<String, usize> = Tree::new();
        let (mut spots, mut rooms): (usize, usize) = (0, 0);
        for (name, mix, i) in MIXES.iter().flat_map(|m| (0..4).map(move |i| (m.0, m.1, i))) {
            let seed: String = format!("wide-{i}");
            let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, &seed, sw::Mode::All.share(), sw::Mode::All, mix, true).unwrap();
            let plan: Vec<gp::Change> = gp::plan_every(&seed, sw::Mode::All, mix, true).unwrap();
            let mut per: Tree<(String, i64), u32> = Tree::new();
            let ordinary = out.iter().flat_map(|x| x.1.iter()).filter(|s| s.to == dl).map(|s| (s.map.clone(), s.hash, "spot"));
            let kill = plan.iter().filter(|c| c.to == dl).map(|c| (c.map.clone(), c.hash, "kill room"));
            for (map, h, at) in ordinary.chain(kill) {
                let van: &[Nd] = sc.vans.get(&map).map(|v| v.as_slice()).unwrap_or(&[]);
                let dungeon: bool = sc.local(&map).guard.dungeon;
                let key: i64 = van.iter().find(|a| crate::placement::hash_of(a) == Some(h)).map(|a| sw::spot(a, dungeon)).unwrap_or(-1);
                let had: u32 = sw::mix(van, dungeon).get(&key).and_then(|m| m.get(dl)).copied().unwrap_or(0);
                *per.entry((map.clone(), key)).or_insert(had) += 1;
                *where_.entry(format!("{at} {map} {key}")).or_insert(0) += 1;
                if at == "spot" {
                    spots += 1;
                } else {
                    rooms += 1;
                }
            }
            for ((map, key), n) in &per {
                assert!(*n <= cap, "{name} {seed}: {n} Dark Links in {map} room {key}");
            }
        }
        for (k, n) in &where_ {
            println!("DARK LINK {k}: {n}");
        }
        println!("DARK LINK over 4 seeds in each of {} mixes: {spots} at ordinary spots, {rooms} in kill rooms, {} places", MIXES.len(), where_.len());
        assert!(spots + rooms > 0);
    }

    #[test]
    fn in_every_the_bag_draws_the_dark_link_copy_and_never_the_original_and_no_copy_stands_in_the_original_s_map() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let (copy, original): (&str, &str) = (crate::difficulty::darklink::CLASS, crate::difficulty::darklink::BASE);
        let (mut copies, mut originals, mut beside): (usize, usize, usize) = (0, 0, 0);
        for (mix, i) in MIXES.iter().flat_map(|m| (0..4).map(move |i| (m.1, i))) {
            let seed: String = format!("wide-{i}");
            let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, &seed, sw::Mode::All.share(), sw::Mode::All, mix, true).unwrap();
            for s in out.iter().flat_map(|x| x.1.iter()) {
                copies += usize::from(s.to == copy);
                originals += usize::from(s.to == original);
                beside += usize::from(s.to == copy && crate::difficulty::darklink::beside_original(&s.map));
            }
            for c in gp::plan_every(&seed, sw::Mode::All, mix, true).unwrap() {
                copies += usize::from(c.to == copy);
                originals += usize::from(c.to == original);
            }
        }
        println!("DARK LINK COPY drawn {copies} times, the original {originals} times, {beside} copies at ordinary spots in the original's map");
        assert!(copies > 0);
        assert_eq!((originals, beside), (0, 0));
    }

    #[test]
    fn no_placeable_kind_takes_half_of_the_ordinary_spots_over_four_seeds_of_every_mix() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let mut by: Tree<String, (usize, usize)> = Tree::new();
        for (mix, i) in MIXES.iter().flat_map(|m| (0..4).map(move |i| (m.1, i))) {
            let seed: String = format!("wide-{i}");
            let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, &seed, sw::Mode::All.share(), sw::Mode::All, mix, true).unwrap();
            for s in out.iter().flat_map(|x| x.1.iter()) {
                by.entry(s.to.clone()).or_default().0 += 1;
            }
            for c in gp::plan_every(&seed, sw::Mode::All, mix, true).unwrap() {
                by.entry(c.to.clone()).or_default().1 += 1;
            }
        }
        let spots: usize = by.values().map(|x| x.0).sum();
        let mut rows: Vec<(&String, &(usize, usize))> = by.iter().collect();
        rows.sort_by(|a, b| (b.1 .0 + b.1 .1).cmp(&(a.1 .0 + a.1 .1)));
        for (k, (s, r)) in &rows {
            println!("DRAWS {k} | {s} | {r} |");
        }
        let d: &Data = ed::data().unwrap();
        let never: Vec<&str> = d.placeable().iter().map(|k| k.id.as_str()).filter(|k| !by.contains_key(*k)).collect();
        println!("DRAWS {} kinds drawn, {spots} at ordinary spots, {} in kill rooms; placeable and never drawn: {never:?}", by.len(), by.values().map(|x| x.1).sum::<usize>());
        let top: usize = by.values().map(|x| x.0).max().unwrap_or(0);
        assert!(spots > 0 && top * 2 < spots, "one kind takes {top} of {spots} ordinary spots");
    }

    #[test]
    fn in_every_the_awake_iron_knuckles_are_drawn_with_no_room_or_map_cap() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let copies: Vec<&str> = crate::difficulty::knuckles::copies();
        let sc: sw::Scan = sw::scan(&mut rf, &none, sw::Mode::All).unwrap();
        let mut by: Tree<String, usize> = Tree::new();
        let mut maps: Tree<String, usize> = Tree::new();
        let mut room_most: u32 = 0;
        for (name, mix, i) in MIXES.iter().flat_map(|m| (0..4).map(move |i| (m.0, m.1, i))) {
            let seed: String = format!("wide-{i}");
            let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, &seed, sw::Mode::All.share(), sw::Mode::All, mix, true).unwrap();
            let plan: Vec<gp::Change> = gp::plan_every(&seed, sw::Mode::All, mix, true).unwrap();
            let mut per: Tree<(String, i64), u32> = Tree::new();
            let ordinary = out.iter().flat_map(|x| x.1.iter()).map(|s| (s.map.clone(), s.hash, s.to.clone(), "spot"));
            let kill = plan.iter().map(|c| (c.map.clone(), c.hash, c.to.clone(), "kill room"));
            for (map, h, to, at) in ordinary.chain(kill).filter(|x| copies.contains(&x.2.as_str())) {
                let van: &[Nd] = sc.vans.get(&map).map(|v| v.as_slice()).unwrap_or(&[]);
                let dungeon: bool = sc.local(&map).guard.dungeon;
                let key: i64 = van.iter().find(|a| crate::placement::hash_of(a) == Some(h)).map(|a| sw::spot(a, dungeon)).unwrap_or(-1);
                let had: u32 = sw::mix(van, dungeon).get(&key).map(|m| m.iter().filter(|e| e.0.contains("IronKnuckle")).map(|e| *e.1).sum()).unwrap_or(0);
                *per.entry((map.clone(), key)).or_insert(had) += 1;
                *by.entry(format!("{to} {at}")).or_insert(0) += 1;
                *maps.entry(format!("{name} {seed} {map}")).or_insert(0) += 1;
            }
            room_most = room_most.max(per.values().copied().max().unwrap_or(0));
        }
        for (k, n) in &by {
            println!("AWAKE KNUCKLE {k}: {n}");
        }
        let most: usize = maps.values().copied().max().unwrap_or(0);
        println!("AWAKE KNUCKLE over 4 seeds in each of {} mixes: {} in all, most in one map of one seed {most}, most in one room {room_most}", MIXES.len(), by.values().sum::<usize>());
        for c in &copies {
            assert!(by.keys().any(|k| k.starts_with(c)), "{c} is never drawn");
        }
        assert!(most > 2, "a map holds at most {most} awake Iron Knuckles: a map cap is still on");
    }

    #[test]
    fn in_every_the_gerudo_fighter_is_drawn_never_beside_a_vanilla_thief_and_never_two_in_a_room() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let fighter: &str = crate::difficulty::gerudo::CLASS;
        let sc: sw::Scan = sw::scan(&mut rf, &none, sw::Mode::All).unwrap();
        let mut spots: usize = 0;
        let mut kills: usize = 0;
        let mut maps: Tree<String, usize> = Tree::new();
        for (name, mix, i) in MIXES.iter().flat_map(|m| (0..4).map(move |i| (m.0, m.1, i))) {
            let seed: String = format!("wide-{i}");
            let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, &seed, sw::Mode::All.share(), sw::Mode::All, mix, true).unwrap();
            let plan: Vec<gp::Change> = gp::plan_every(&seed, sw::Mode::All, mix, true).unwrap();
            kills += plan.iter().filter(|c| c.to == fighter).count();
            for (o, ss) in &out {
                let raw: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
                let built: Nd = crate::byml::Byml::parse(&raw).unwrap().root;
                let list: &[Nd] = built.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]);
                for s in ss.iter().filter(|s| s.to == fighter) {
                    let a: &Nd = list.iter().find(|a| crate::placement::hash_of(a) == Some(s.hash)).unwrap();
                    assert_eq!(a.get("Dynamic").and_then(|d| d.get(crate::difficulty::gerudo::NO_RECORD)), Some(&Nd::Bool(false)), "{name} {seed} {}", s.map);
                }
            }
            let mut per: Tree<(String, i64), u32> = Tree::new();
            for s in out.iter().flat_map(|x| x.1.iter()).filter(|s| s.to == fighter) {
                assert!(!crate::difficulty::gerudo::among_thieves(&s.map), "{name} {seed}: a Gerudo fighter in {} beside the vanilla thieves", s.map);
                let van: &[Nd] = sc.vans.get(&s.map).map(|v| v.as_slice()).unwrap_or(&[]);
                let dungeon: bool = sc.local(&s.map).guard.dungeon;
                let key: i64 = van.iter().find(|a| crate::placement::hash_of(a) == Some(s.hash)).map(|a| sw::spot(a, dungeon)).unwrap_or(-1);
                *per.entry((s.map.clone(), key)).or_insert(0) += 1;
                *maps.entry(format!("{name} {seed} {}", s.map)).or_insert(0) += 1;
                spots += 1;
            }
            for ((map, key), n) in &per {
                assert!(*n <= 1, "{name} {seed}: {n} Gerudo fighters in {map} room {key}");
            }
        }
        let most: usize = maps.values().copied().max().unwrap_or(0);
        let places: BS<&str> = maps.keys().filter_map(|k| k.rsplit(' ').next()).collect();
        println!("GERUDO FIGHTER over 4 seeds in each of {} mixes: {spots} at ordinary spots, {kills} in kill rooms, {} maps, most in one map of one seed {most}", MIXES.len(), places.len());
        assert!(spots > 0, "the Gerudo fighter is never drawn");
        assert_eq!(kills, 0);
        assert!(crate::difficulty::gerudo::among_thieves("GerudoFortress_Adult") && !crate::difficulty::gerudo::among_thieves("HyruleField_Adult"));
    }

    #[test]
    fn every_mix_over_wide_candidates_draws_only_candidates_and_never_on_a_shut_placement() {
        let w: Wide = Wide::plan().unwrap();
        let d: &Data = ed::data().unwrap();
        let spots: Vec<(&Placement, Vec<&str>)> = d.placements.iter().filter(|p| p.hash.is_some() && p.scope != ed::Scope::DreamWorld).map(|p| (p, w.cands(&p.map, p.hash.unwrap()).iter().map(|k| k.gyaml).collect())).collect();
        for (_, mix) in MIXES {
            for seed in 0..200u64 {
                let mut deal: Deal = Deal::new(*mix).unwrap();
                let sp: Vec<crate::difficulty::swap_mix::Spot> = spots.iter().map(|(p, c)| crate::difficulty::swap_mix::Spot { hash: p.hash.unwrap(), from: p.kind.as_str(), cands: c.clone() }).collect();
                if *mix == Mix::Shuffle {
                    deal.shuffle(&sp, &mut Rng::from_text(&format!("wide|{seed}")));
                }
                for (p, c) in &spots {
                    let mut rng: Rng = Rng::from_text(&format!("wide|{seed}|{}", p.id));
                    let Some(i) = deal.pick(c, p.hash.unwrap(), &mut rng) else {
                        continue;
                    };
                    assert!(!shut(&w, p), "{mix:?} {} got {}", p.id, c[i]);
                    assert!(d.fits(c[i], &p.id) && (!c[i].contains("IronKnuckle") || crate::difficulty::knuckles::base_of(c[i]).is_some()), "{mix:?} {} {}", p.id, c[i]);
                    assert!(ed::stands_in(d.kind(c[i]).unwrap(), p).is_ok() && !own(p), "{mix:?} seed {seed}: {} took {} that does not stand in", p.id, c[i]);
                }
            }
        }
    }

    #[test]
    fn both_moblins_are_drawn_over_the_seeds_and_never_in_a_timed_room_or_where_they_do_not_fit() {
        let w: Wide = Wide::plan().unwrap();
        let d: &Data = ed::data().unwrap();
        let moblins: [&str; 2] = ["Enemy_Moblin", "Enemy_Moblin_Club"];
        assert!(moblins.iter().all(|m| w.kinds.iter().any(|k| k.gyaml == *m) && sw::TIMED_NOT.contains(m)));
        let spots: Vec<(&Placement, Vec<&str>)> = d.placements.iter().filter(|p| p.hash.is_some() && p.scope != ed::Scope::DreamWorld).map(|p| (p, w.cands(&p.map, p.hash.unwrap()).iter().map(|k| k.gyaml).collect())).collect();
        let timed = |p: &Placement| -> bool { sw::TIMED.iter().any(|t| t.0 == p.map && t.1.is_none_or(|r| p.room.is_some_and(|x| r.contains(&(x as i32))))) };
        let mut drawn: [usize; 2] = [0, 0];
        let mut spread: BS<&str> = BS::new();
        for (p, c) in &spots {
            assert!(!timed(p) || c.iter().all(|g| !moblins.contains(g)), "{} {} takes a Moblin in a timed room", p.map, p.id);
            for m in &moblins {
                if c.contains(m) {
                    assert!(d.fits(m, &p.id), "{} {} {m}", p.map, p.id);
                    spread.insert(p.map.as_str());
                }
            }
        }
        for (_, mix) in MIXES {
            for seed in 0..200u64 {
                let mut deal: Deal = Deal::new(*mix).unwrap();
                let sp: Vec<crate::difficulty::swap_mix::Spot> = spots.iter().map(|(p, c)| crate::difficulty::swap_mix::Spot { hash: p.hash.unwrap(), from: p.kind.as_str(), cands: c.clone() }).collect();
                if *mix == Mix::Shuffle {
                    deal.shuffle(&sp, &mut Rng::from_text(&format!("wide|{seed}")));
                }
                for (p, c) in &spots {
                    let mut rng: Rng = Rng::from_text(&format!("wide|{seed}|{}", p.id));
                    let Some(i) = deal.pick(c, p.hash.unwrap(), &mut rng) else {
                        continue;
                    };
                    for (j, m) in moblins.iter().enumerate() {
                        if c[i] == *m {
                            assert!(!timed(p), "{mix:?} seed {seed}: {} {} drew {m} in a timed room", p.map, p.id);
                            drawn[j] += 1;
                        }
                    }
                }
            }
        }
        println!("MOBLINS drawn over {} mixes and 200 seeds: spear {} club {}, both can stand in {} maps", MIXES.len(), drawn[0], drawn[1], spread.len());
        assert!(drawn[0] > 0 && drawn[1] > 0, "{drawn:?}");
    }

    #[test]
    fn every_kept_placement_stays_its_own_kind_over_fifty_seeds_and_every_mix_in_the_every_enemy_scope() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let d: &Data = ed::data().unwrap();
        let kept: BS<u64> = d.kept().iter().filter_map(|p| p.hash).collect();
        let mut sc: sw::Scan = sw::scan(&mut rf, &none, sw::Mode::All).unwrap();
        let vans: &Tree<String, Vec<Nd>> = &sc.vans;
        let held = |m: &String| -> bool { vans.get(m).is_some_and(|v| v.iter().any(|a| crate::placement::hash_of(a).is_some_and(|h| kept.contains(&h)))) };
        let maps: BS<String> = sc.by.keys().filter(|m| held(m)).cloned().collect();
        let reached: BS<u64> = maps.iter().flat_map(|m| sc.vans[m].iter().filter_map(crate::placement::hash_of)).filter(|h| kept.contains(h)).collect();
        sc.by.retain(|m, _| maps.contains(m));
        let all: Vec<Nd> = sc.vans.values().flatten().cloned().collect();
        let mut w: Wide = Wide::built(&rf, &all, &sc.seen).unwrap();
        let foes: BS<u64> = gate_data::catalog().unwrap().iter().flat_map(|g| g.foes.iter().map(|f| f.hash)).filter(|h| kept.contains(h)).collect();
        println!("KEEP {} kept placements, {} in {} swappable maps {maps:?}, {} kill-room foes", kept.len(), reached.len(), maps.len(), foes.len());
        let mut bad: Tree<u64, BS<String>> = Tree::new();
        let (mut runs, mut swaps, mut kills): (usize, usize, usize) = (0, 0, 0);
        for n in 0..50 {
            let seed: String = format!("keep{n}");
            for (name, mix) in MIXES {
                let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_scanned(&mut rf, &none, &sc, Some(&mut w), &seed, sw::Mode::All.share(), sw::Mode::All, *mix).unwrap();
                for s in out.iter().flat_map(|x| x.1.iter()) {
                    swaps += 1;
                    if kept.contains(&s.hash) {
                        bad.entry(s.hash).or_default().insert(format!("{name} {} -> {}", s.from, s.to));
                    }
                }
                for c in gp::plan_every(&seed, sw::Mode::All, *mix, true).unwrap() {
                    kills += 1;
                    if kept.contains(&c.hash) {
                        bad.entry(c.hash).or_default().insert(format!("{name} kill room {} -> {}", c.from, c.to));
                    }
                }
                runs += 1;
            }
        }
        for (h, how) in &bad {
            println!("KEEP CHANGED {h:016x} {:?}", how);
        }
        println!("KEEP {runs} runs: {swaps} changes outside kill rooms, {kills} in kill rooms, {} kept placements changed", bad.len());
        assert_eq!(runs, 300);
        assert!(swaps > 0 && kills > 0 && !reached.is_empty());
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn the_older_scopes_change_no_kept_placement_either() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let kept: BS<u64> = ed::data().unwrap().kept().iter().filter_map(|p| p.hash).collect();
        for m in [sw::Mode::Ground, sw::Mode::Any, sw::Mode::Logic, sw::Mode::All] {
            let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, "keep0", m.share(), m, Mix::PureRandom, false).unwrap();
            let plan: Vec<gp::Change> = gp::plan_every("keep0", m, Mix::PureRandom, false).unwrap();
            let hit: Vec<u64> = out.iter().flat_map(|x| x.1.iter().map(|s| s.hash)).chain(plan.iter().map(|c| c.hash)).filter(|h| kept.contains(h)).collect();
            println!("KEEP {m:?}: {} changes, {} kept placements changed", out.iter().map(|x| x.1.len()).sum::<usize>() + plan.len(), hit.len());
            assert!(hit.is_empty(), "{m:?}: {hit:x?}");
        }
    }
}
