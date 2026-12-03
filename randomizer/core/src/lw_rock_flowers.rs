use std::collections::HashMap as Map;
use std::path::Path as P;

use crate::difficulty::extras::{gyaml, tally};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const GYAML: &str = "Obj_BombFlower_A_03";
pub const TARGETS: [&str; 2] = ["Banc/GoronCity/GoronCity_Child_Dynamic.bcett.byml.zs", "Banc/GoronCity/GoronCity_Adult_Dynamic.bcett.byml.zs"];
pub const FROM: [[u64; 2]; 2] = [[7_966_326_031_307_316_945, 4_547_230_728_780_892_731], [9_706_505_068_154_001_370, 7_238_665_186_396_676_143]];
pub const SPOTS: [[f32; 2]; 2] = [[16.68, 0.58], [17.97, -4.03]];
pub const ROCK_X: f32 = 16.07;
pub const MIN_PROP: f32 = 0.9;
pub const MIN_ARRIVE: f32 = 2.5;
pub const ADDED: [[(u64, u32); 2]; 2] = [
    [(0x4D2B_7A19_E3C6_58A1, 0x9E3D_5B71), (0x4D2B_7A19_E3C6_58A2, 0x6C14_A8F3)],
    [(0x4D2B_7A19_E3C6_58B1, 0x2F87_D0C5), (0x4D2B_7A19_E3C6_58B2, 0xB3A9_41E7)],
];
pub const NOTE: &str = "Two bomb flowers grow on the wall on the Lost Woods side of the rock between Lost Woods and Goron City, at the height of the two already on the Goron City side, in both the child and the adult map. Din's Fire lights them and their blast breaks the rock.";

fn floats(n: &Node, k: &str) -> Res<[f32; 3]> {
    let a: &[Node] = n.get(k).and_then(|v| v.as_arr()).ok_or(E::Format("rock flowers: a bomb flower has no position or rotation, the game files differ"))?;
    let mut o: [f32; 3] = [0.0; 3];
    for (i, v) in a.iter().take(3).enumerate() {
        o[i] = match v {
            Node::F32(f) => *f,
            _ => return Err(E::Format("rock flowers: a bomb flower has a position or rotation that is not a number, the game files differ")),
        };
    }
    Ok(o)
}

pub fn mirrored(r: [f32; 3]) -> [f32; 3] {
    [r[0], -r[1], -r[2]]
}

fn flower(from: &Node, h: u64, srt: u32, xz: [f32; 2]) -> Res<Node> {
    let t: [f32; 3] = floats(from, "Translate")?;
    let r: [f32; 3] = mirrored(floats(from, "Rotate")?);
    let mut out: Node = from.clone();
    out.set("Hash", Node::U64(h));
    out.set("Phive", Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(h))]))]));
    out.set("SRTHash", Node::U32(srt));
    out.set("Rotate", Node::Arr(r.iter().map(|v| Node::F32(*v)).collect()));
    out.set("Translate", Node::Arr(vec![Node::F32(xz[0]), Node::F32(t[1]), Node::F32(xz[1])]));
    if let Node::Map(m) = &mut out {
        m.retain(|e| e.0 != "Presence" && e.0 != "Links");
    }
    Ok(out)
}

pub fn template(y: &Byml, h: u64) -> Res<Node> {
    let list: &[Node] = y.root.get("Actors").and_then(|l| l.as_arr()).ok_or(E::Format("rock flowers: the map has no actors"))?;
    let a: &Node = list.iter().find(|a| hash_of(a) == Some(h)).ok_or(E::Format("rock flowers: the wall bomb flower to copy is not in the map, the game files differ"))?;
    if gyaml(a) != GYAML {
        return Err(E::Format("rock flowers: the actor to copy is not a bomb flower, the game files differ"));
    }
    Ok(a.clone())
}

pub fn add(y: &mut Byml, from: &[u64; 2], set: &[(u64, u32); 2]) -> Res<()> {
    let src: [Node; 2] = [template(y, from[0])?, template(y, from[1])?];
    let list: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|l| l.as_arr_mut()).ok_or(E::Format("rock flowers: the map has no actors"))?;
    for (i, s) in src.iter().enumerate() {
        list.push(flower(s, set[i].0, set[i].1, SPOTS[i])?);
    }
    Ok(())
}

pub fn bytes(raw: &[u8], from: &[u64; 2], set: &[(u64, u32); 2]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let mut seen: Map<u64, u32> = Map::new();
    tally(&y.root, &mut seen);
    for s in set {
        if seen.contains_key(&s.0) {
            return Err(E::Msg(format!("rock flowers: the hash {} is already used in the map, the patch was applied twice or the game files differ", s.0)));
        }
    }
    add(&mut y, from, set)?;
    y.write()
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, work: &P) -> Res<()> {
    for (i, f) in TARGETS.iter().enumerate() {
        crate::staging::edit_staged(rf, more, work, f, true, |b| bytes(b, &FROM[i], &ADDED[i]))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::extras::{files, raw};
    use crate::logic_items::ItemId;
    use crate::rules::{eval, Age, Ctx};
    use crate::search::{explore, Search};
    use crate::slice::data::Data;
    use crate::slice::fill::vanilla_place;
    use crate::slice::logic::world_with;
    use crate::world::{Exit, Placement, World};
    use std::path::PathBuf as PB;

    fn root() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Banc/GoronCity").is_dir() { Some(p) } else { None }
    }

    fn passes(items: &[&str]) -> bool {
        let d: Data = Data::load().unwrap();
        let w: World = world_with(&d, &[("open_forest", "open")]).unwrap();
        let none: Placement = Placement::new(vanilla_place(&w, &d).unwrap().item.len());
        let have: Vec<ItemId> = items.iter().map(|n| w.item(n).unwrap()).collect();
        let s: Search = explore(&w, &none, &have);
        let x: &Exit = w.exits.iter().find(|x| x.name == "GC Woods Warp -> Goron City").unwrap();
        let c: Ctx = Ctx { cnt: &s.cnt, age: Some(Age::Child), tod: 0, region: x.from, q: Some(&s) };
        x.rule.always || (!x.rule.never && eval(&x.rule.node, &c))
    }

    #[test]
    fn the_logic_still_counts_dins_fire_for_the_rock_from_the_lost_woods_side() {
        assert!(passes(&["Dins Fire", "Magic Meter"]));
        assert!(passes(&["Bomb Bag"]));
        assert!(!passes(&["Dins Fire"]));
        assert!(!passes(&[]));
        let all: String = crate::slice::world_files::all().join("\n");
        assert_eq!(all.matches("\"GC Woods Warp Open\": \"can_blast_or_smash or can_use(Dins_Fire)\"").count(), 1);
        assert!(all.contains("can_blast_or_smash or can_use(Dins_Fire) or can_use(Bow) or"));
        assert!(!all.contains("din_fire_rock"));
    }

    fn built() -> Vec<Out> {
        let mut rf: Romfs = Romfs::open(&root().unwrap()).unwrap();
        let mut more: Vec<Out> = Vec::new();
        stage(&mut rf, &mut more, &std::env::temp_dir().join("rock-flowers-no-such-work")).unwrap();
        more
    }

    fn actors(o: &Out) -> Vec<Node> {
        let mut rf: Romfs = Romfs::open(&root().unwrap()).unwrap();
        let b: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
        Byml::parse(&b).unwrap().root.get("Actors").unwrap().as_arr().unwrap().to_vec()
    }

    fn base(rf: &mut Romfs, f: &str) -> Vec<Node> {
        Byml::parse(&raw(rf, &|_| None, f).unwrap().0).unwrap().root.get("Actors").unwrap().as_arr().unwrap().to_vec()
    }

    #[test]
    fn each_goron_city_map_gains_exactly_two_flowers_and_nothing_else_changes() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let outs: Vec<Out> = built();
        assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), TARGETS.to_vec());
        for (i, o) in outs.iter().enumerate() {
            let was: Vec<Node> = base(&mut rf, &o.path);
            let now: Vec<Node> = actors(o);
            assert_eq!(now.len(), was.len() + 2, "{}", o.path);
            assert_eq!(&now[..was.len()], &was[..]);
            for (k, a) in now[was.len()..].iter().enumerate() {
                assert_eq!(gyaml(a), GYAML);
                assert_eq!(hash_of(a), Some(ADDED[i][k].0));
                assert_eq!(a.get("SRTHash"), Some(&Node::U32(ADDED[i][k].1)));
                assert!(a.get("Presence").is_none() && a.get("Links").is_none());
                let src: &Node = was.iter().find(|w| hash_of(w) == Some(FROM[i][k])).unwrap();
                let t: [f32; 3] = floats(src, "Translate").unwrap();
                assert_eq!(crate::difficulty::extras::pos(a), Some([SPOTS[k][0], t[1], SPOTS[k][1]]));
                assert_eq!(floats(a, "Rotate").unwrap(), mirrored(floats(src, "Rotate").unwrap()));
            }
        }
    }

    #[test]
    fn the_new_hashes_and_marks_are_unused_in_every_map() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let mut seen: Map<u64, u32> = Map::new();
        let mut srt: Vec<u32> = Vec::new();
        for f in files(&rf).unwrap() {
            let y: Byml = Byml::parse(&raw(&mut rf, &|_| None, &f).unwrap().0).unwrap();
            tally(&y.root, &mut seen);
            srt.extend(y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter_map(|a| match a.get("SRTHash") { Some(Node::U32(s)) => Some(*s), _ => None }));
        }
        for (h, s) in ADDED.iter().flatten() {
            assert!(*h > u32::MAX as u64 && !seen.contains_key(h), "{h}");
            assert!(!srt.contains(s), "{s}");
        }
        let all: Vec<u64> = ADDED.iter().flatten().map(|x| x.0).collect();
        assert_eq!(all.iter().collect::<std::collections::HashSet<&u64>>().len(), all.len());
    }

    #[test]
    fn a_second_patch_is_refused() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let mut more: Vec<Out> = built();
        assert!(stage(&mut rf, &mut more, &std::env::temp_dir().join("rock-flowers-no-such-work")).is_err());
    }

    #[test]
    fn the_flowers_mirror_the_city_flowers_across_the_rock_and_stand_clear_of_the_arrival_point_and_every_prop() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let arrive: [f32; 3] = [21.7, 104.94, -2.54];
        for (i, f) in TARGETS.iter().enumerate() {
            let was: Vec<Node> = base(&mut rf, f);
            for (k, h) in FROM[i].iter().enumerate() {
                let src: &Node = was.iter().find(|w| hash_of(w) == Some(*h)).unwrap();
                let t: [f32; 3] = floats(src, "Translate").unwrap();
                assert!((2.0 * ROCK_X - t[0] - SPOTS[k][0]).abs() < 0.02, "{f} {k}");
                assert!((t[2] - SPOTS[k][1]).abs() < 0.5, "{f} {k}");
                assert!(SPOTS[k][0] > ROCK_X);
            }
            for p in &was {
                let Some(q) = crate::difficulty::extras::pos(p) else { continue };
                if gyaml(p).starts_with("Land_") {
                    for s in SPOTS {
                        let d: f32 = ((q[0] - s[0]).powi(2) + (q[2] - s[1]).powi(2)).sqrt();
                        assert!(d >= MIN_PROP || (q[1] - 106.4).abs() > 1.0, "{f} {} {d}", gyaml(p));
                    }
                }
            }
        }
        for s in SPOTS {
            assert!(((s[0] - arrive[0]).powi(2) + (s[1] - arrive[2]).powi(2)).sqrt() >= MIN_ARRIVE);
        }
    }
}
