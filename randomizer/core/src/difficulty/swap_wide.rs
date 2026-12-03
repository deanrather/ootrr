use std::collections::{BTreeMap as Tree, BTreeSet as BS, HashMap as Map};
use std::sync::OnceLock as Once;

use crate::byml::Node;
use crate::difficulty::enemy_data::{self as ed, Data, Placement};
use crate::difficulty::gate_data::{self, Gate, Rule};
use crate::difficulty::horde::{self, Class, Kind};
use crate::difficulty::swap_fit::{self as sf, Table};
use crate::difficulty::swap_plando::{self as sp, Entry};
use crate::difficulty::swap_plando_stage as ps;
use crate::error::{Error as E, Res};
use crate::romfs::Romfs;

pub const EVERY: &str = "every";
pub const LINKED_WHY: &str = "needs its linked parts, not carried yet";
pub const NOTE: &str = "Enemy randomizer (every enemy): as All kinds, and at each changeable enemy that no door, counter or link waits on, every kind in the bag of data/enemy_kinds.json that the enemy data says fits the spot and that enemy plando could place there without forcing a rule can be drawn too. Those kinds are copied from an unlinked placement of their own in the game files. Rooms that open on kills and placements with links keep the All kinds choices, so the item logic is the same as All kinds. Kinds the Kokiri Sword alone may not beat are never added where the child must beat them. Experimental, untested in the game.";

pub fn generic(g: &str) -> bool {
    ps::target(g).is_none()
}

pub fn kinds() -> Res<&'static [Kind]> {
    static K: Once<Result<Vec<Kind>, String>> = Once::new();
    let made = || -> Result<Vec<Kind>, String> {
        let d: &'static Data = ed::data().map_err(|e| e.to_string())?;
        Ok(d.bag().into_iter().filter(|k| generic(&k.id) && k.id != horde::wake_kind()).map(|k| Kind { gyaml: k.id.as_str(), class: Class::Flat, fun: 0, lift: 0.0, group: 0, away: false }).collect())
    };
    match K.get_or_init(made) {
        Ok(v) => Ok(v),
        Err(e) => Err(E::Msg(e.clone())),
    }
}

pub struct Wide {
    pub kinds: Vec<&'static Kind>,
    pub shapes: Tree<&'static str, Vec<(String, Node)>>,
    at: Map<(String, u64), Vec<&'static Placement>>,
    watched: BS<&'static str>,
    table: Table,
    gates: Vec<Gate>,
    rules: Vec<Rule>,
    data: &'static Data,
}

impl Wide {
    pub fn plan() -> Res<Wide> {
        let d: &'static Data = ed::data()?;
        let mut at: Map<(String, u64), Vec<&'static Placement>> = Map::new();
        for p in &d.placements {
            if let Some(h) = p.hash {
                at.entry((p.map.clone(), h)).or_default().push(p);
            }
        }
        let watched: BS<&'static str> = d.gates.values().flat_map(|g| g.watches.iter().map(|w| w.placement.as_str())).collect();
        Ok(Wide { kinds: kinds()?.iter().collect(), shapes: Tree::new(), at, watched, table: sf::table()?, gates: gate_data::catalog()?, rules: gate_data::rules()?, data: d })
    }

    pub fn built(rf: &Romfs, every: &[Node], seen: &Map<u64, u32>) -> Res<Wide> {
        let mut w: Wide = Wide::plan()?;
        let mut keep: Vec<&'static Kind> = Vec::new();
        for k in kinds()? {
            if !rf.has(&ps::pack(k.gyaml))? {
                continue;
            }
            let Some((s, d)) = ps::donor_for(every, seen, k.gyaml) else {
                continue;
            };
            if d.is_some_and(ps::linked) {
                continue;
            }
            w.shapes.insert(k.gyaml, s);
            keep.push(k);
        }
        w.kinds = keep;
        Ok(w)
    }

    pub fn open(&self, map: &str, h: u64) -> Option<&[&'static Placement]> {
        let v: &Vec<&'static Placement> = self.at.get(&(map.to_string(), h))?;
        v.iter().all(|p| p.attachments.is_empty() && !self.watched.contains(p.id.as_str())).then_some(v.as_slice())
    }

    pub fn cands(&self, map: &str, h: u64) -> Vec<&'static Kind> {
        let Some(at) = self.open(map, h) else {
            return Vec::new();
        };
        let Some(s) = self.table.spots.get(&(map.to_string(), h)) else {
            return Vec::new();
        };
        self.kinds.iter().copied().filter(|k| self.takes(k.gyaml, at, s)).collect()
    }

    fn takes(&self, g: &str, at: &[&Placement], s: &sf::Spot) -> bool {
        let Some(k) = self.data.kind(g) else {
            return false;
        };
        if !at.iter().all(|p| ed::fits(k, p)) {
            return false;
        }
        let e: Entry = Entry { map: Some(s.map.clone()), hash: s.hash, kind: g.to_string(), at: None, yaw: None };
        let (ws, out): (Vec<crate::difficulty::swap_why::Why>, Vec<String>) = sp::whys(&self.table, &self.gates, &self.rules, &e, s, true);
        ws.is_empty() && out.is_empty()
    }

    pub fn shape(&self, g: &str) -> Option<&Vec<(String, Node)>> {
        self.shapes.get(g)
    }

    pub fn has(&self, g: &str) -> bool {
        self.shapes.contains_key(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::swap as sw;
    use crate::difficulty::swap_mix::{Deal, Mix, MIXES};
    use crate::rng::Rng;

    fn shut(w: &Wide, p: &Placement) -> bool {
        !p.attachments.is_empty() || w.watched.contains(p.id.as_str())
    }

    #[test]
    fn no_watched_or_linked_placement_gets_a_wide_kind_and_every_wide_kind_fits() {
        let w: Wide = Wide::plan().unwrap();
        let d: &Data = ed::data().unwrap();
        let (mut open, mut with, mut pairs): (usize, usize, usize) = (0, 0, 0);
        for p in d.placements.iter().filter(|p| p.hash.is_some()) {
            let c: Vec<&Kind> = w.cands(&p.map, p.hash.unwrap());
            if shut(&w, p) {
                assert!(c.is_empty(), "{} {} gets {c:?}", p.map, p.id);
                continue;
            }
            open += 1;
            with += usize::from(!c.is_empty());
            pairs += c.len();
            for k in &c {
                assert!(d.fits(k.gyaml, &p.id), "{} {} {}", p.map, p.id, k.gyaml);
                assert!(!k.gyaml.contains("Moblin") && !k.gyaml.contains("IronKnuckle"), "{}", k.gyaml);
                assert!(d.in_bag(k.gyaml) && generic(k.gyaml), "{}", k.gyaml);
            }
        }
        println!("WIDE PLAN kinds {} open placements {open} with a wide kind {with} pairs {pairs}", w.kinds.len());
        assert!(with > 0 && !w.kinds.is_empty());
    }

    fn game() -> Option<Romfs> {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            eprintln!("OOTRR_ROMFS is not set: this game-file test is skipped");
            return None;
        };
        Some(Romfs::open(std::path::Path::new(&root)).unwrap())
    }

    #[test]
    fn every_mix_in_the_every_enemy_scope_builds_and_keeps_wide_kinds_off_watched_and_linked_placements() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let d: &Data = ed::data().unwrap();
        let w: Wide = Wide::plan().unwrap();
        let scoped: usize = d.placements.iter().filter(|p| p.scope == ed::Scope::Enemy).count();
        let base: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, "wide-0", sw::Mode::All.share(), sw::Mode::All, Mix::Random, false).unwrap();
        let old: BS<&str> = base.iter().flat_map(|x| x.1.iter().map(|s| s.to.as_str())).collect();
        println!("WIDE all kinds (Random, no wide bag): {} changed, {} kinds drawn", base.iter().map(|x| x.1.len()).sum::<usize>(), old.len());
        let mut total_wide: usize = 0;
        for (name, mix) in MIXES {
            let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, "wide-0", sw::Mode::All.share(), sw::Mode::All, *mix, true).unwrap();
            let swaps: Vec<&sw::Swap> = out.iter().flat_map(|x| x.1.iter()).collect();
            let mut kinds: BS<&str> = BS::new();
            let (mut wide, mut rank): (usize, u64) = (0, 0);
            let deal: Deal = Deal::new(Mix::Random).unwrap();
            for s in &swaps {
                kinds.insert(s.to.as_str());
                rank += deal.rank(&s.to) as u64;
                assert!(!s.to.contains("Moblin") && !s.to.contains("IronKnuckle"), "{name}: {} {:016x} {}", s.map, s.hash, s.to);
                if !generic(&s.to) {
                    continue;
                }
                wide += 1;
                let at: &[&Placement] = w.open(&s.map, s.hash).unwrap_or_else(|| panic!("{name}: {} {:016x} took {} but is watched, linked or unknown", s.map, s.hash, s.to));
                assert!(at.iter().all(|p| d.fits(&s.to, &p.id)), "{name}: {} {:016x} {}", s.map, s.hash, s.to);
            }
            total_wide += wide;
            let n: usize = swaps.len();
            println!("WIDE {name}: {n} changed of {scoped} enemy placements ({:.1}%), {wide} to a wide kind, {} kinds drawn ({} of them wide), mean rank {:.2}", 100.0 * n as f64 / scoped as f64, kinds.len(), kinds.iter().filter(|g| generic(g)).count(), rank as f64 / n.max(1) as f64);
        }
        assert!(total_wide > 0);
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
        for r in c.rows.iter().filter(|r| r.why != Some(crate::difficulty::swap_why::Why::DreamWorld)) {
            if let Some(h) = r.hash {
                rows.entry(h).or_insert(r);
            }
        }
        let out: Vec<(crate::staging::Out, Vec<sw::Swap>)> = sw::made_mixed(&mut rf, &none, "wide-0", sw::Mode::All.share(), sw::Mode::All, Mix::Random, true).unwrap();
        let swapped: Map<u64, String> = out.iter().flat_map(|x| x.1.iter()).map(|s| (s.hash, s.to.clone())).collect();
        let killed: BS<u64> = crate::difficulty::gate_plan::plan_for("wide-0", sw::Mode::All).unwrap().into_iter().map(|g| g.hash).collect();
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
    }

    fn held_back(g: &str) -> bool {
        ["Moblin", "IronKnuckle", "Scrub", "Skulltula_Gold"].iter().any(|x| g.contains(x)) || g.starts_with(crate::difficulty::swap::BOSS) || g.starts_with(crate::difficulty::swap::MINIBOSS) || sp::NEVER.contains(&g)
    }

    #[test]
    fn the_bag_holds_every_kind_plando_can_place_except_the_held_back_and_the_linked() {
        let Some(mut rf) = game() else {
            return;
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let sc: crate::difficulty::swap::Scan = crate::difficulty::swap::scan(&mut rf, &none, crate::difficulty::swap::Mode::All).unwrap();
        let every: Vec<Node> = sc.vans.values().flatten().cloned().collect();
        let pool: crate::difficulty::swap::Pool = crate::difficulty::swap::Pool { here: Tree::new(), all: sc.all.clone() };
        let t: Table = sf::table().unwrap();
        let d: &Data = ed::data().unwrap();
        let mut want: Vec<String> = Vec::new();
        let mut linked: Vec<String> = Vec::new();
        for g in sp::kinds(&t) {
            let built: bool = if generic(&g) { rf.has(&ps::pack(&g)).unwrap() && ps::donor_for(&every, &sc.seen, &g).is_some() } else { ps::target(&g).and_then(|k| ps::shape_in(&pool, &every, &sc.seen, k.gyaml)).is_some() };
            if !sp::placeable(&t, &g) || !built || held_back(&g) {
                continue;
            }
            if ps::copied_linked(&pool, &every, &sc.seen, &g) {
                println!("BAG {g} LINKED");
                linked.push(g);
            } else {
                println!("BAG {g} IN");
                want.push(g);
            }
        }
        let have: Vec<String> = d.bag().iter().map(|k| k.id.clone()).collect();
        let extra: Vec<&String> = have.iter().filter(|g| !want.contains(g)).collect();
        let missing: Vec<&String> = want.iter().filter(|g| !have.contains(g)).collect();
        println!("BAG COUNT in {} linked {} plando kinds {} extra {extra:?} missing {missing:?}", have.len(), linked.len(), sp::kinds(&t).len());
        assert!(missing.is_empty(), "plando can place these and they are not in the bag: {missing:?}");
        for g in &linked {
            assert_eq!(d.kind(g).and_then(|k| k.bag.why.as_deref()), Some(LINKED_WHY), "{g}");
        }
        for g in &have {
            assert!(!held_back(g), "{g}");
        }
    }

    #[test]
    fn every_mix_over_wide_candidates_draws_only_candidates_and_never_on_a_shut_placement() {
        let w: Wide = Wide::plan().unwrap();
        let d: &Data = ed::data().unwrap();
        let spots: Vec<(&Placement, Vec<&str>)> = d.placements.iter().filter(|p| p.hash.is_some()).map(|p| (p, w.cands(&p.map, p.hash.unwrap()).iter().map(|k| k.gyaml).collect())).collect();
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
                    assert!(d.fits(c[i], &p.id) && !c[i].contains("Moblin") && !c[i].contains("IronKnuckle"), "{mix:?} {} {}", p.id, c[i]);
                }
            }
        }
    }
}
