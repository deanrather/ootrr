use super::ambush::{actor, fresh, list, vec3};
use super::enemy_presence::{presence as pr, KEY as PK};
use super::extras::{gyaml, raw, room, ROOM};
use super::spawner_presence::soul_of as so;
use super::surprises::dst;
use crate::byml::{Byml, Node};
use crate::custom_enemies::mad_scrub::ungroup;
use crate::enemy_souls::Mode as SM;
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::qol::Have;
use crate::rng::Rng;
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

pub const FILE: &str = "Banc/DodongoCavern/DodongoCavern_Static.bcett.byml.zs";
pub const OTHER: &str = "Banc/DodongoCavern/DodongoCavern_Dynamic.bcett.byml.zs";
pub const STATUE: &str = "Obj_AmosStatue_A_01";
pub const ARMOS: &str = "Enemy_Amos";
pub const SOUL: &str = "Armos";
pub const SALT: &str = "dodongo-armos-statue";
pub const PAIRS: [[u64; 2]; 2] = [[0x9b4a08419de081f6, 0x56b7b1d67ffe622b], [0xc5d96212a4903561, 0xd717495c3ee4396f]];

pub fn allowed(groups: Option<&[String]>) -> bool {
    match groups {
        None => true,
        Some(xs) => xs.iter().any(|g| g.eq_ignore_ascii_case(SOUL)),
    }
}

pub fn chosen(seed: &str) -> [u64; 2] {
    let mut rng: Rng = Rng::from_text(&format!("{SALT}:{seed}"));
    PAIRS.map(|p| p[rng.below(2) as usize])
}

fn swap(y: &mut Byml, old: u64, new: u64, soul: Option<&str>) -> Res<()> {
    let bad = || E::Msg(format!("armos statues: the statue {old:016x} is not in {FILE} as expected, the game files differ"));
    let acts: &mut Vec<Node> = list(y, "Actors")?;
    let s: &mut Node = acts.iter_mut().find(|a| hash_of(a) == Some(old) && gyaml(a) == STATUE).ok_or_else(bad)?;
    let at: [f32; 3] = vec3(s, "Translate").ok_or_else(bad)?;
    let rot: [f32; 3] = vec3(s, "Rotate").ok_or_else(bad)?;
    let r: i32 = room(s).ok_or_else(bad)?;
    let mut a: Node = actor(ARMOS, new, at, rot);
    a.set("Dynamic", Node::Map(vec![(ROOM.to_string(), Node::I32(r))]));
    if let Some(f) = soul {
        a.set(PK, pr(f));
    }
    *s = a;
    for a in acts.iter_mut() {
        let Some(l) = a.get_mut("Links").and_then(|l| l.as_arr_mut()) else {
            continue;
        };
        let n: usize = l.len();
        l.retain(|x| dst(x) != Some(old));
        if l.is_empty() && n > 0 {
            a.remove("Links");
        }
    }
    ungroup(y, &[old]);
    Ok(())
}

pub fn stage(rf: &mut Romfs, have: Have, seed: &str, souls: SM) -> Res<Vec<Out>> {
    let soul: Option<String> = if souls.on() {
        Some(so(souls, Some(SOUL), FILE).ok_or(E::Format("armos statues: the Armos has no soul"))?)
    } else {
        None
    };
    let (b, id): (Vec<u8>, Option<u32>) = raw(rf, have, FILE)?;
    let (o, _): (Vec<u8>, Option<u32>) = raw(rf, have, OTHER)?;
    let mut y: Byml = Byml::parse(&b)?;
    for old in chosen(seed) {
        let new: u64 = fresh(&[&b, &o], &format!("{SALT} {old:016x}"));
        swap(&mut y, old, new, soul.as_deref())?;
    }
    let new: Vec<u8> = y.write()?;
    Ok(vec![Out { path: FILE.to_string(), old: b.len(), new: new.len(), z: zs::compress_raw(&new, Some(id.unwrap_or(BANC_DICT)))? }])
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap as Map, HashSet as Set};

    use super::*;
    use crate::difficulty::extras::tally;
    use crate::difficulty::{stage_planned_mode as planned, Opts};
    use crate::enemy_rando::swap_mix::Mix;

    const LONE: u64 = 0x8342f68da2a61311;
    const ROOM_2: u64 = 16565238229438510448;
    const REQUEST: &str = "EventRequestActor";

    fn game() -> Option<Romfs> {
        let Some(root) = ootrr_game::test_romfs::env_os() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return None;
        };
        Some(Romfs::open(std::path::Path::new(&root)).unwrap())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn acts(y: &Byml) -> &[Node] {
        y.root.get("Actors").and_then(Node::as_arr).unwrap()
    }

    fn by_hash(y: &Byml, h: u64) -> Option<&Node> {
        acts(y).iter().find(|a| hash_of(a) == Some(h))
    }

    fn built(rf: &mut Romfs, outs: &[Out]) -> Byml {
        let o: &Out = outs.iter().find(|o| o.path == FILE).unwrap();
        Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap()
    }

    fn holds(y: &Byml, k: &str, h: u64) -> bool {
        let mut n: Map<u64, u32> = Map::new();
        tally(y.root.get(k).unwrap(), &mut n);
        n.contains_key(&h)
    }

    fn links_to(y: &Byml, gy: &str, h: u64) -> bool {
        acts(y).iter().filter(|a| gyaml(a) == gy).any(|a| a.get("Links").and_then(Node::as_arr).unwrap_or(&[]).iter().any(|l| dst(l) == Some(h)))
    }

    fn check(was: &Byml, now: &Byml, seed: &str, soul: Option<&str>) {
        let gone: [u64; 2] = chosen(seed);
        let old: Set<u64> = acts(was).iter().filter_map(hash_of).collect();
        let foes: Vec<&Node> = acts(now).iter().filter(|a| gyaml(a) == ARMOS).collect();
        assert_eq!(foes.len(), 2, "{seed}");
        assert_eq!(acts(now).iter().filter(|a| gyaml(a) == STATUE).count(), 3, "{seed}");
        assert_eq!(acts(now).len(), acts(was).len(), "{seed}");
        assert_eq!(by_hash(now, LONE), by_hash(was, LONE), "{seed}: the room 12 statue changed");
        let mut all: Map<u64, u32> = Map::new();
        tally(&now.root, &mut all);
        for (i, h) in gone.iter().enumerate() {
            let kept: u64 = PAIRS[i].into_iter().find(|x| x != h).unwrap();
            let s: &Node = by_hash(was, *h).unwrap();
            let a: &Node = foes.iter().find(|a| a.get("Translate") == s.get("Translate")).unwrap();
            assert_eq!(a.get("Rotate"), s.get("Rotate"), "{seed}");
            assert_eq!(a.get("Dynamic"), Some(&Node::Map(vec![(ROOM.to_string(), Node::I32([2, 11][i]))])), "{seed}");
            assert_eq!(a.get(PK), soul.map(pr).as_ref(), "{seed}");
            assert!(!old.contains(&hash_of(a).unwrap()), "{seed}");
            assert!(!all.contains_key(h), "{seed}: {h:016x} is still named in the map");
            assert_eq!(by_hash(now, kept).map(gyaml), Some(STATUE), "{seed}");
        }
        let (g2, k2): (u64, u64) = (gone[0], PAIRS[0].into_iter().find(|x| *x != gone[0]).unwrap());
        assert_eq!(by_hash(now, k2), by_hash(was, k2), "{seed}: the statue left for the switch changed");
        assert!(links_to(was, REQUEST, g2) && !links_to(now, REQUEST, g2), "{seed}");
        assert!(links_to(now, REQUEST, k2), "{seed}");
        for k in ["AiGroups", "FarDeleteGroups", "SimultaneousGroups"] {
            assert!(holds(was, k, g2) && !holds(now, k, g2) && holds(now, k, k2), "{seed}: {k}");
        }
        let refs = |y: &Byml| -> Vec<Node> {
            let gs: &[Node] = y.root.get("AiGroups").and_then(Node::as_arr).unwrap();
            gs.iter().find(|g| hash_of(g) == Some(ROOM_2)).and_then(|g| g.get("References")).and_then(Node::as_arr).unwrap().to_vec()
        };
        let want: Vec<Node> = refs(was).into_iter().filter(|r| r.get("Reference") != Some(&Node::U64(g2))).collect();
        assert_eq!(refs(now), want, "{seed}");
        assert_eq!(refs(was).len(), want.len() + 1, "{seed}");
        let k11: u64 = PAIRS[1].into_iter().find(|x| *x != gone[1]).unwrap();
        assert_eq!(by_hash(now, k11).unwrap().get("Links"), None, "{seed}");
    }

    #[test]
    fn each_seed_picks_the_same_statues_and_seeds_differ_in_both_rooms() {
        let all: Vec<[u64; 2]> = (0..64).map(|i| chosen(&format!("seed {i}"))).collect();
        assert_eq!(all, (0..64).map(|i| chosen(&format!("seed {i}"))).collect::<Vec<[u64; 2]>>());
        for (i, p) in PAIRS.iter().enumerate() {
            for h in p {
                assert!(all.iter().any(|c| c[i] == *h), "{h:016x} is never picked");
            }
        }
        assert_eq!(all.iter().collect::<Set<&[u64; 2]>>().len(), 4);
    }

    #[test]
    fn one_statue_of_each_pair_becomes_an_armos_and_nothing_names_it_any_more() {
        let Some(mut rf) = game() else {
            return;
        };
        let was: Byml = rf.read_byml(FILE).unwrap();
        let mut seen: Set<[u64; 2]> = Set::new();
        for i in 0..64 {
            let seed: String = format!("seed {i}");
            if !seen.insert(chosen(&seed)) {
                continue;
            }
            for (mode, flag) in [(SM::Off, None), (SM::Enemies, Some("Ootrr_EnemySoul_Armos")), (SM::Regional, so(SM::Regional, None, FILE).as_deref())] {
                let outs: Vec<Out> = stage(&mut rf, &none, &seed, mode).unwrap();
                assert_eq!(outs.len(), 1);
                let now: Byml = built(&mut rf, &outs);
                check(&was, &now, &seed, flag);
            }
        }
        assert_eq!(seen.len(), 4);
    }

    #[test]
    fn the_new_armos_has_the_fields_of_the_games_own() {
        let Some(mut rf) = game() else {
            return;
        };
        let y: Byml = rf.read_byml(OTHER).unwrap();
        let v: &Node = by_hash(&y, 0xded2ba72553a8f48).unwrap();
        let outs: Vec<Out> = stage(&mut rf, &none, "s", SM::Off).unwrap();
        let now: Byml = built(&mut rf, &outs);
        let keys = |n: &Node| -> Vec<String> {
            let Node::Map(m) = n else { panic!("not a map") };
            let mut k: Vec<String> = m.iter().map(|e| e.0.clone()).collect();
            k.sort();
            k
        };
        for a in acts(&now).iter().filter(|a| gyaml(a) == ARMOS) {
            assert_eq!(keys(a), keys(v));
            assert_eq!(keys(a.get("Dynamic").unwrap()), keys(v.get("Dynamic").unwrap()));
        }
    }

    #[test]
    fn the_swap_comes_with_the_enemy_randomizer_only() {
        let Some(mut rf) = game() else {
            return;
        };
        let was: Byml = rf.read_byml(FILE).unwrap();
        for (mode, flag) in [(SM::Off, None), (SM::Enemies, Some("Ootrr_EnemySoul_Armos"))] {
            let on: Opts = Opts { mix: Mix::PureRandom, ..Opts::default() };
            let outs: Vec<Out> = planned(&mut rf, &on, &none, "s", &[], &mut Vec::new(), &mut false, mode).unwrap();
            let now: Byml = built(&mut rf, &outs);
            for h in chosen("s") {
                let s: &Node = by_hash(&was, h).unwrap();
                let a: &Node = acts(&now).iter().find(|a| gyaml(a) == ARMOS && a.get("Translate") == s.get("Translate")).unwrap();
                assert_eq!(a.get(PK), flag.map(pr).as_ref(), "{mode:?}");
                assert!(by_hash(&now, h).is_none(), "{mode:?}");
            }
            assert_eq!(acts(&now).iter().filter(|a| gyaml(a) == STATUE).count(), 3, "{mode:?}");
        }
        let off: Opts = Opts { mix: Mix::Vanilla, encounters: true, ..Opts::default() };
        let outs: Vec<Out> = planned(&mut rf, &off, &none, "s", &[], &mut Vec::new(), &mut false, SM::Off).unwrap();
        let now: Byml = if outs.iter().any(|o| o.path == FILE) { built(&mut rf, &outs) } else { was.clone() };
        assert_eq!(acts(&now).iter().filter(|a| gyaml(a) == STATUE).count(), 5);
        assert!(!acts(&now).iter().any(|a| gyaml(a) == ARMOS));
        let filtered: Opts = Opts { mix: Mix::PureRandom, groups: Some(vec!["Keese".to_string()]), ..Opts::default() };
        let outs: Vec<Out> = planned(&mut rf, &filtered, &none, "s", &[], &mut Vec::new(), &mut false, SM::Off).unwrap();
        let now: Byml = if outs.iter().any(|o| o.path == FILE) { built(&mut rf, &outs) } else { was };
        assert_eq!(acts(&now).iter().filter(|a| gyaml(a) == STATUE).count(), 5);
        assert!(!acts(&now).iter().any(|a| gyaml(a) == ARMOS));
    }

    #[test]
    fn allowed_checks_the_armos_group_case_insensitively() {
        assert!(allowed(None));
        assert!(allowed(Some(&["armos".to_string()])));
        assert!(allowed(Some(&["Keese".to_string(), "Armos".to_string()])));
        assert!(!allowed(Some(&[])));
        assert!(!allowed(Some(&["Keese".to_string(), "Lizalfos".to_string()])));
    }
}
