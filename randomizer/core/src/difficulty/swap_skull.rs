use crate::byml::Node as N;
use crate::difficulty::extras::{gyaml, pos};
use crate::difficulty::swap_ceiling as sc;
use crate::difficulty::horde::{self as hz, Kind as K};
use crate::difficulty::swap::{self as sp, Beat as Bt, Guard as G, Pool as P};
use crate::difficulty::swap_rules as rl;
use crate::difficulty::swap_why::Why as W;
use std::sync::OnceLock as Once;

pub const HANGING: &str = "Enemy_Skulltula";
pub const WALL: &str = "Enemy_Skullwalltula";
pub const CEILING: &str = "Enemy_Wallmaster";

pub const BOOT_KEY: &str = "Wallmaster_BootEventName";
pub const BOOT_EVENT: &str = "Enemy_Wallmaster_ReturnToEntrance";

pub fn bare() -> &'static Vec<(String, N)> {
    static B: Once<Vec<(String, N)>> = Once::new();
    B.get_or_init(|| vec![(BOOT_KEY.to_string(), N::Str(BOOT_EVENT.to_string()))])
}

pub fn ceiling(map: &str, a: &N, g: &G, have: &[&K]) -> Option<&'static K> {
    ceiling_if(map, a, g, have, open(g, a))
}

pub fn ceiling_if(map: &str, a: &N, g: &G, have: &[&K], up: bool) -> Option<&'static K> {
    let k: &'static K = hz::kind(CEILING)?;
    (gyaml(a) == HANGING && up && !have.iter().any(|o| o.gyaml == CEILING) && !sp::kept(map, CEILING) && sp::fits(map, k, g) && !over_arrival(a, g)).then_some(k)
}

pub fn over_arrival(a: &N, g: &G) -> bool {
    pos(a).is_some_and(|p| sc::covers(&g.arrivals, p))
}

pub fn refused(a: &N, g: &G, from: &str, to: &str) -> bool {
    from == HANGING && to == CEILING && over_arrival(a, g)
}

pub fn wall(g: &str) -> Option<&'static K> {
    if g == WALL { hz::kind(WALL) } else { None }
}

pub fn open(g: &G, a: &N) -> bool {
    g.child && !rl::tight(g, a)
}

pub fn beaten(g: &G, a: &N, from: &str, to: &str) -> bool {
    sp::beat(to) == Bt::Blade || (from == HANGING && to == CEILING && open(g, a))
}

pub fn wall_options(map: &str, a: &N, pool: &P, g: &G) -> Vec<&'static K> {
    wall_options_if(map, a, pool, g, open(g, a))
}

pub fn wall_options_if(map: &str, a: &N, pool: &P, g: &G, up: bool) -> Vec<&'static K> {
    if !up {
        return Vec::new();
    }
    pool.kinds().into_iter().filter_map(|o| wall_why(map, a, o, g).ok()).collect()
}

pub fn wall_why(map: &str, a: &N, o: &str, g: &G) -> Result<&'static K, W> {
    if !hz::percher(o) {
        return Err(W::Percher);
    }
    let k: &'static K = sp::sourced(o)?;
    if sp::kept(map, k.gyaml) {
        Err(W::KeptKind)
    } else if !sp::fits(map, k, g) {
        Err(W::MapRule)
    } else if sp::beat(k.gyaml) != Bt::Blade {
        Err(W::Blade)
    } else if !rl::allowed(g, a, k.gyaml) {
        Err(W::RoomRule)
    } else {
        Ok(k)
    }
}

pub fn onto_wall(a: &N, from: &K, to: &K, shape: &[(String, N)], dungeon: bool) -> N {
    let mut n: N = sp::swapped(a, from, to, shape, dungeon);
    if let Some(t) = a.get("Translate") {
        n.set("Translate", t.clone());
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::extras::{files, gyaml, own_body, pos, room, tally, tied, EXT, KEYS, OWN, ROOM, SKIP_DIR};
    use crate::difficulty::swap::{Mode as Md, Swap as Sw};
    use crate::difficulty::swap_any::{self as sa, Site as St};
    use crate::placement::hash_of;
    use crate::rng::Rng as Rg;
    use crate::romfs::Romfs as Rf;
    use std::collections::{BTreeMap, HashMap as Map, HashSet as Set};

    fn put(g: &str, h: u64, p: [f32; 3], r: Option<[f32; 3]>, rm: i32, dynamic: Vec<(&str, N)>) -> N {
        let mut d: Vec<(String, N)> = dynamic.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        d.push((ROOM.to_string(), N::I32(rm)));
        d.sort_by(|a, b| a.0.cmp(&b.0));
        let mut m: Vec<(String, N)> = vec![("Dynamic".to_string(), N::Map(d)), ("Gyaml".to_string(), N::Str(g.to_string())), ("Hash".to_string(), N::U64(h))];
        m.push(("Phive".to_string(), N::Map(vec![("Placement".to_string(), N::Map(vec![("ID".to_string(), N::U64(h))]))])));
        if let Some(r) = r {
            m.push(("Rotate".to_string(), N::Arr(r.iter().map(|v| N::F32(*v)).collect())));
        }
        m.push(("SRTHash".to_string(), N::U32(h as u32)));
        m.push(("Translate".to_string(), N::Arr(p.iter().map(|v| N::F32(*v)).collect())));
        N::Map(m)
    }

    fn donors() -> Vec<N> {
        ["Enemy_Wallmaster", "Enemy_Keese", "Enemy_Keese_Ice", "Enemy_Poe", "Enemy_Wolfos"].iter().enumerate().map(|(i, g)| put(g, 0x8_0000_0000 + i as u64, [900.0, 50.0, 900.0], None, 99, vec![("Far", N::Bool(true))])).collect()
    }

    const TILT: [f32; 3] = [1.57, 0.0, 0.6];

    fn rooms(g: &str) -> Vec<N> {
        vec![
            put(g, 0x6_0000_0001, [0.0, 10.0, 0.0], Some(TILT), 3, Vec::new()),
            put(g, 0x6_0000_0002, [100.0, 10.0, 0.0], Some(TILT), 4, Vec::new()),
            put("Obj_EnemyCounter_A_09", 0x6_0000_0003, [100.0, 0.0, 0.0], None, 4, Vec::new()),
            put(g, 0x6_0000_0004, [200.0, 10.0, 0.0], Some(TILT), 5, Vec::new()),
            put("Obj_Shutter", 0x6_0000_0005, [200.0, 0.0, 0.0], None, 5, vec![(sa::LOCK_KEY, N::Bool(true))]),
        ]
    }

    fn both(map: &str, list: &[N], seed: &str) -> [(Vec<N>, Vec<(u64, String, String)>); 2] {
        let all: Vec<N> = list.iter().cloned().chain(donors()).collect();
        let mut seen: Map<u64, u32> = Map::new();
        for a in &all {
            tally(a, &mut seen);
        }
        let pool: P = P { here: sp::donors(list, &seen), all: sp::donors(&all, &seen) };
        let g: G = sp::guard(map, list, &seen);
        let vanilla: Set<u64> = list.iter().filter_map(hash_of).collect();
        let mut same: Vec<N> = list.to_vec();
        let mut mixed: Map<i64, Map<String, u32>> = sp::mix(list, g.dungeon);
        let a: Vec<(u64, String, String)> = sp::swap_list(map, &mut same, &vanilla, &pool, &g, &seen, &mut mixed, 100, &mut Rg::from_text(seed), &mut crate::difficulty::swap_mix::Deal::plain());
        let s: St = sa::site(list, None);
        let mut any: Vec<N> = list.to_vec();
        let mut mixed: Map<i64, Map<String, u32>> = sp::mix(list, g.dungeon);
        let mut placed: Vec<[f32; 3]> = Vec::new();
        let b: Vec<(u64, String, String)> = sa::swap_list(map, &mut any, &vanilla, &pool, &g, &s, &seen, None, &mut mixed, &mut placed, 100, seed, false, &mut crate::difficulty::swap_mix::Deal::plain(), None);
        [(same, a), (any, b)]
    }

    const SEEDS: &[&str] = &["a", "b", "c", "d", "e", "f", "g", "h"];

    #[test]
    fn a_hanging_skulltula_becomes_a_wallmaster_on_a_child_map_only_outside_counted_and_locked_rooms() {
        for seed in SEEDS {
            for (_, sw) in both("InsideTheDekuTree", &rooms(HANGING), seed) {
                assert_eq!(sw, vec![(0x6_0000_0001, HANGING.to_string(), CEILING.to_string())], "{seed}");
            }
            let [(_, same), (_, any)]: [(Vec<N>, Vec<(u64, String, String)>); 2] = both("ForestTemple", &rooms(HANGING), seed);
            assert!(same.iter().chain(any.iter()).all(|s| s.0 != 0x6_0000_0002), "{seed}: a counted adult room took a Wallmaster");
            assert!(same.iter().all(|s| s.0 != 0x6_0000_0004 || s.2 == CEILING));
        }
    }

    #[test]
    fn no_wallmaster_replaces_a_skulltula_whose_area_would_hold_an_arrival_point_in_any_mode() {
        let a: N = put(HANGING, 0x6_0000_0001, [0.0, 10.0, 0.0], Some(TILT), 3, Vec::new());
        let edge: f32 = sc::SIZE[0] + sc::MARGIN;
        let long: f32 = sc::SIZE[2] + sc::MARGIN;
        let site: St = sa::site(&[], None);
        let k: &K = hz::kind(HANGING).unwrap();
        let base = || -> G {
            let seen: Map<u64, u32> = Map::from([(0x6_0000_0001, OWN)]);
            let mut g: G = sp::guard("InsideTheDekuTree", std::slice::from_ref(&a), &seen);
            g.local.insert(CEILING.to_string());
            g
        };
        let at = |p: [f32; 3]| -> G {
            let mut g: G = base();
            g.arrivals = vec![p];
            g
        };
        assert!(open(&base(), &a), "open");
        assert!(sp::fits("InsideTheDekuTree", hz::kind(CEILING).unwrap(), &base()), "fits");
        assert!(!sp::kept("InsideTheDekuTree", CEILING), "kept");
        for (p, held) in [([edge - 0.1, 0.0, 0.0], true), ([0.0, 0.0, -long + 0.1], true), ([edge + 0.1, 0.0, 0.0], false), ([0.0, 0.0, long + 0.1], false)] {
            let g: G = at(p);
            assert_eq!(ceiling("InsideTheDekuTree", &a, &g, &[]).is_none(), held, "ground {p:?}");
            let r: Result<(&K, sa::Fit), W> = sa::ceiling_why("InsideTheDekuTree", &a, k, &g, &site, &[]);
            assert_eq!(r.is_err(), held, "any {p:?}");
            if held {
                assert_eq!(r.err(), Some(W::Arrival));
            }
        }
        assert!(ceiling("InsideTheDekuTree", &a, &base(), &[]).is_some());
        assert!(sa::ceiling_why("InsideTheDekuTree", &a, k, &base(), &site, &[]).is_ok());
    }

    #[test]
    fn a_wallmaster_in_the_donor_pool_is_refused_over_an_arrival_point_by_every_route() {
        let a: N = put(HANGING, 0x6_0000_0001, [0.0, 10.0, 0.0], Some(TILT), 3, Vec::new());
        let k: &K = hz::kind(HANGING).unwrap();
        let seen: Map<u64, u32> = Map::from([(0x6_0000_0001, OWN)]);
        let pool: P = P { here: BTreeMap::new(), all: sp::donors(&donors(), &seen) };
        assert!(pool.kinds().contains(&CEILING));
        let site: St = sa::site(&[], None);
        let mut g: G = sp::guard("InsideTheDekuTree", std::slice::from_ref(&a), &seen);
        g.local.insert(CEILING.to_string());
        let ground = |g: &G| -> bool { sp::options("InsideTheDekuTree", &a, k, &pool, g).iter().any(|o| o.gyaml == CEILING) };
        let any = |g: &G| -> bool { sa::options("InsideTheDekuTree", &a, k, &pool, g, &site, &[], false).iter().any(|o| o.0.gyaml == CEILING) };
        let why = |g: &G| -> Result<(&K, sa::Fit), W> { sa::option_why("InsideTheDekuTree", &a, k, CEILING, g, &site, &[], false) };
        assert!(ground(&g) && any(&g) && why(&g).is_ok());
        g.arrivals = vec![[1.0, 0.0, 0.0]];
        assert!(!ground(&g) && !any(&g));
        assert_eq!(why(&g).err(), Some(W::Arrival));
        assert!(refused(&a, &g, HANGING, CEILING) && !refused(&a, &g, WALL, CEILING) && !refused(&a, &g, HANGING, "Enemy_Keese"));
    }

    #[test]
    fn a_wall_skulltula_on_a_child_map_becomes_a_keese_on_the_same_spot_and_stays_everywhere_else() {
        let mut to: Set<String> = Set::new();
        for seed in SEEDS {
            for (out, sw) in both("InsideTheDekuTree", &rooms(WALL), seed) {
                assert_eq!(sw.len(), 1, "{seed}: {sw:?}");
                assert!(sw[0].0 == 0x6_0000_0001 && sw[0].1 == WALL && hz::percher(&sw[0].2), "{seed}: {sw:?}");
                let was: &N = &rooms(WALL)[0];
                assert!(out[0].get("Translate") == was.get("Translate") && out[0].get("Rotate") == was.get("Rotate") && room(&out[0]) == Some(3));
                to.insert(sw[0].2.clone());
            }
            for map in ["ForestTemple", "HyruleField_Adult"] {
                for (_, sw) in both(map, &rooms(WALL), seed) {
                    assert!(sw.is_empty(), "{map} {seed}: {sw:?}");
                }
            }
        }
        assert_eq!(to.len(), 2, "{to:?}");
        assert!(wall(WALL).is_some() && wall(HANGING).is_none() && sp::class(WALL).is_none());
    }

    #[test]
    fn the_bare_wallmaster_donor_writes_only_the_room_key_and_the_no_name_boot_event() {
        let from: N = put(HANGING, 0x9_0000_0001, [0.0, 10.0, 0.0], Some(TILT), 3, Vec::new());
        let k: &K = hz::kind(CEILING).unwrap();
        let f: &K = hz::kind(HANGING).unwrap();
        let n: N = sp::swapped(&from, f, k, bare(), true);
        let want: Vec<(String, N)> = vec![(ROOM.to_string(), N::I32(3)), (BOOT_KEY.to_string(), N::Str(BOOT_EVENT.to_string()))];
        assert_eq!(n.get("Dynamic"), Some(&N::Map(want)));
        assert!(n.get("Name").is_none());
        assert_eq!(BOOT_EVENT, "Enemy_Wallmaster_ReturnToEntrance");
    }

    fn boot_names(list: &[N], out: &mut Set<String>) {
        for a in list {
            if let Some(s) = a.get("Dynamic").and_then(|d| d.get(BOOT_KEY)).and_then(|v| v.as_str()) {
                out.insert(s.to_string());
            }
        }
    }

    #[test]
    fn every_wallmaster_boot_event_name_a_build_writes_or_the_game_has_is_an_event_setting_row() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Rf = Rf::open(&root).unwrap();
        let rows: Set<String> = crate::event_chests::resolve::table(&mut rf).unwrap().into_keys().collect();
        let mut vanilla: Set<String> = Set::new();
        for f in files(&rf).unwrap() {
            if f.ends_with(EXT) {
                let y: crate::byml::Byml = rf.read_byml(&f).unwrap();
                boot_names(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]), &mut vanilla);
            }
        }
        let mut built: Set<String> = Set::new();
        let mut wrote: usize = 0;
        for mode in [Md::Ground, Md::Any, Md::All] {
            for i in 0..4 {
                let all: Vec<(crate::staging::Out, Vec<Sw>)> = sp::made_as(&mut rf, &none, &format!("er-skull-{i}"), mode.share(), mode).unwrap();
                wrote += all.iter().flat_map(|x| x.1.iter()).filter(|w| w.to == CEILING).count();
                for (o, _) in &all {
                    let y: crate::byml::Byml = crate::byml::Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
                    boot_names(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]), &mut built);
                }
            }
        }
        eprintln!("boot names: {} vanilla {vanilla:?}, {} built {built:?}, {wrote} Wallmasters placed", vanilla.len(), built.len());
        let bad: Vec<&String> = vanilla.iter().chain(built.iter()).filter(|n| !rows.contains(*n)).collect();
        assert!(bad.is_empty(), "not EventSetting rows: {bad:?}");
        assert!(wrote > 0 && built.contains(BOOT_EVENT), "no built Wallmaster carried the name");
    }

    #[test]
    fn upstream_kills_a_wallmaster_as_it_kills_a_skulltula_and_also_with_the_boomerang_and_a_keese_with_the_kokiri_sword() {
        let j: crate::logic_json::Json = crate::logic_json::parse(include_str!("../../../../data/logic/LogicHelpers.json")).unwrap();
        let rule = |k: &str| -> String { j.get(k).and_then(|x| x.as_str()).unwrap().to_string() };
        let damage: String = rule("can_child_damage");
        let child: &str = damage.strip_prefix("is_child and (").and_then(|x| x.strip_suffix(')')).unwrap();
        assert!(child.contains("Boomerang or "));
        assert_eq!(rule("can_kill_wallmaster"), "has_soul(Wallmaster) and (is_adult or can_child_damage)");
        assert_eq!(rule("can_kill_skulltula"), format!("has_soul(Skulltula) and (is_adult or {})", child.replace("Boomerang or ", "")));
        assert!(rule("can_kill_keese").contains("Kokiri_Sword") && rule("can_child_damage").contains("Kokiri_Sword"));
        assert_eq!(sp::beat(HANGING), Bt::Blade);
        assert_eq!(sp::beat(CEILING), Bt::More);
    }

    #[test]
    fn presence_and_physics_keys_alone_never_stop_a_swap() {
        let mut a: N = put("Enemy_Keese", 0x7_0000_0001, [0.0, 10.0, 0.0], None, 3, Vec::new());
        a.set("IsPhysicsStable", N::Bool(true));
        let flag: N = N::Map(vec![("FlagName".to_string(), N::Str("SomeFlag".to_string())), ("IsCheckLazy".to_string(), N::Bool(false)), ("IsNegation".to_string(), N::Bool(true))]);
        a.set("Presence", flag);
        let mut seen: Map<u64, u32> = Map::new();
        tally(&a, &mut seen);
        assert!(sp::free(&a, &seen));
        let mut named: N = a.clone();
        named.set("Name", N::Str("x".to_string()));
        assert!(!sp::free(&named, &seen));
        let (_, sw): (Vec<N>, Vec<(u64, String, String)>) = both("ForestTemple", &[a.clone()], "a").into_iter().next().unwrap();
        assert_eq!(sw.len(), 1);
    }

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn keyed(a: &N) -> bool {
        matches!(a, N::Map(m) if m.iter().any(|e| sp::EXTRA_KEYS.contains(&e.0.as_str())))
    }

    #[test]
    fn twelve_builds_change_child_skulltulas_only_outside_kill_rooms_and_presence_keys_stop_nothing() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Rf = Rf::open(&root).unwrap();
        let mut seen: Map<u64, u32> = Map::new();
        let mut maps: BTreeMap<String, Vec<N>> = BTreeMap::new();
        for f in files(&rf).unwrap() {
            let y: crate::byml::Byml = rf.read_byml(&f).unwrap();
            tally(&y.root, &mut seen);
            if !f.ends_with(EXT) || !f.starts_with(sp::SCENES) || f.starts_with(SKIP_DIR) {
                continue;
            }
            if let Some(m) = hz::map_of(&f) {
                maps.entry(m).or_default().extend(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().cloned());
            }
        }
        let (mut carry, mut free_now, mut only): (usize, usize, usize) = (0, 0, 0);
        let mut why: BTreeMap<String, usize> = BTreeMap::new();
        for (map, van) in maps.iter().filter(|(m, _)| hz::wanted(m)) {
            for a in van.iter().filter(|a| keyed(a) && (sp::class(gyaml(a)).is_some() || wall(gyaml(a)).is_some())) {
                carry += 1;
                if sp::free(a, &seen) {
                    free_now += 1;
                    continue;
                }
                let N::Map(m) = a else { continue };
                let extra: Vec<&str> = m.iter().map(|e| e.0.as_str()).filter(|k| !KEYS.contains(k) && !sp::EXTRA_KEYS.contains(k)).collect();
                let h: u64 = hash_of(a).unwrap();
                let reason: String = if !extra.is_empty() {
                    format!("other placement keys {extra:?}")
                } else if tied(a) {
                    "an event, game-data or drop key".to_string()
                } else if seen.get(&h) != Some(&OWN) {
                    "something points at it".to_string()
                } else if !own_body(a, h) || pos(a).is_none() {
                    "a shared physics body or no position".to_string()
                } else {
                    only += 1;
                    "only Presence or IsPhysicsStable".to_string()
                };
                eprintln!("blocked|{map}|{}|{h:x}|{reason}", gyaml(a));
                *why.entry(reason).or_insert(0) += 1;
            }
        }
        eprintln!("rule 1: {carry} pool placements carry Presence or IsPhysicsStable, {free_now} may change, blocked {why:?}");
        assert_eq!(only, 0);
        assert!(free_now > 0);
        let gates: Vec<crate::difficulty::gate_data::Gate> = crate::difficulty::gate_data::catalog().unwrap();
        let bound: Set<u64> = gates.iter().flat_map(|g| g.foes.iter().map(|f| f.hash)).collect();
        let mut kc: BTreeMap<String, usize> = BTreeMap::new();
        let mut skulls: BTreeMap<String, usize> = BTreeMap::new();
        for mode in [Md::Ground, Md::Any] {
            for i in 0..6 {
                let seed: String = format!("er-skull-{i}");
                let all: Vec<(crate::staging::Out, Vec<Sw>)> = sp::made_as(&mut rf, &none, &seed, sp::SHARE, mode).unwrap();
                for w in all.iter().flat_map(|x| x.1.iter()) {
                    let van: &[N] = &maps[&w.map];
                    let p: &N = van.iter().find(|x| hash_of(x) == Some(w.hash)).unwrap();
                    let g: G = sp::guard(&w.map, van, &seen);
                    let tag: String = format!("{mode:?} {} -> {}", w.from, w.to);
                    if keyed(p) {
                        *kc.entry(tag.clone()).or_insert(0) += 1;
                        assert!(!bound.contains(&w.hash), "{seed} {tag}: a kill-room enemy changed");
                    }
                    if !sp::child(&w.map) || (w.from != HANGING && w.from != WALL) {
                        continue;
                    }
                    assert!(!rl::tight(&g, p) && !bound.contains(&w.hash), "{seed} {tag} {:x} in a counted, locked or kill room", w.hash);
                    assert!(w.from != WALL || hz::percher(&w.to), "{seed} {tag}");
                    assert!(w.from != HANGING || w.to == CEILING, "{seed} {tag}");
                    eprintln!("skull|{mode:?}|{seed}|{}|{:x}|{}|{}|{:?}", w.map, w.hash, w.from, w.to, room(p));
                    *skulls.entry(tag).or_insert(0) += 1;
                }
            }
        }
        eprintln!("placements with Presence or IsPhysicsStable changed over 12 builds: {kc:?}");
        eprintln!("child-map Skulltulas changed over 12 builds: {skulls:?}");
        assert!(kc.values().sum::<usize>() > 0);
        for mode in ["Ground", "Any"] {
            for from in [HANGING, WALL] {
                assert!(skulls.iter().any(|(k, n)| k.starts_with(&format!("{mode} {from} ->")) && *n > 0), "{mode} {from}: {skulls:?}");
            }
        }
    }
}
