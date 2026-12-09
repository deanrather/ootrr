use std::collections::HashSet;

use crate::byml::{Byml, Node};
use crate::difficulty::extras::{files, gyaml, raw, EXT, SKIP_DIR};
use crate::error::{Error, Res};
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

const SCRUBS: &[&str] = &["Enemy_Scrub_Mad", "Enemy_Scrub_Deku"];
const PRE: &str = "Enemy_Scrub_";
const END: &str = "_Leaf";
const GROUPS: &[&str] = &["FarDeleteGroups", "SimultaneousGroups"];

fn num(n: Option<&Node>) -> Option<u64> {
    match n {
        Some(Node::U64(x)) => Some(*x),
        Some(Node::I64(x)) => Some(*x as u64),
        _ => None,
    }
}

fn acts(y: &Byml) -> &[Node] {
    y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[])
}

fn owner(leaf: &str) -> Option<&'static str> {
    match leaf {
        "Enemy_Scrub_Mad_Leaf" => Some("Enemy_Scrub_Mad"),
        "Enemy_Scrub_Deku_Leaf" => Some("Enemy_Scrub_Deku"),
        _ => None,
    }
}

fn held(a: &Node) -> bool {
    gyaml(a).starts_with(PRE) && gyaml(a).ends_with(END)
}

fn leads(a: &Node, to: impl Fn(u64) -> bool) -> bool {
    a.get("Links").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter_map(|l| num(l.get("Dst"))).any(to)
}

fn scrubs(y: &Byml) -> HashSet<(u64, &str)> {
    acts(y).iter().map(|a| (hash_of(a), gyaml(a))).filter(|x| SCRUBS.contains(&x.1)).filter_map(|x| x.0.map(|h| (h, x.1))).collect()
}

fn strip(y: &mut Byml, changed: &HashSet<u64>) -> Res<Vec<u64>> {
    let live: HashSet<(u64, String)> = scrubs(y).into_iter().map(|(h, s)| (h, s.to_string())).collect();
    let gone: Vec<u64> = acts(y).iter().filter(|a| held(a) && leads(a, |d| changed.contains(&d)) && !owner(gyaml(a)).is_some_and(|s| leads(a, |d| live.contains(&(d, s.to_string()))))).filter_map(hash_of).collect();
    if gone.is_empty() {
        return Ok(gone);
    }
    let mine = |h: Option<u64>| -> bool { h.is_some_and(|h| gone.contains(&h)) };
    if let Some(l) = y.root.get_mut("Actors").and_then(|l| l.as_arr_mut()) {
        l.retain(|a| !mine(hash_of(a)));
    }
    if let Some(a) = acts(y).iter().find(|a| leads(a, |d| gone.contains(&d))) {
        return Err(Error::Msg(format!("enemy randomizer: {} still links to the leaf of a changed scrub", gyaml(a))));
    }
    for g in y.root.get_mut("AiGroups").and_then(|l| l.as_arr_mut()).into_iter().flatten() {
        if let Some(l) = g.get_mut("References").and_then(|l| l.as_arr_mut()) {
            l.retain(|r| !mine(num(r.get("Reference"))));
        }
    }
    for k in GROUPS {
        if let Some(l) = y.root.get_mut(k).and_then(|l| l.as_arr_mut()) {
            l.retain_mut(|g| {
                let Some(m) = g.as_arr_mut() else { return true };
                let n: usize = m.len();
                m.retain(|x| !mine(num(Some(x))));
                m.len() == n || m.len() > 1
            });
        }
    }
    Ok(gone)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let none = |_: &str| -> Option<Vec<u8>> { None };
    let mut out: Vec<Out> = Vec::new();
    for f in files(rf)?.iter().filter(|f| f.ends_with(EXT) && !f.starts_with(SKIP_DIR)) {
        let van: Byml = Byml::parse(&raw(rf, &none, f)?.0)?;
        let was: HashSet<(u64, &str)> = scrubs(&van);
        if was.is_empty() {
            continue;
        }
        let (b, id): (Vec<u8>, Option<u32>) = raw(rf, have, f)?;
        let mut y: Byml = Byml::parse(&b)?;
        let changed: HashSet<u64> = was.difference(&scrubs(&y)).map(|x| x.0).collect();
        if strip(&mut y, &changed)?.is_empty() {
            continue;
        }
        let new: Vec<u8> = y.write()?;
        out.push(Out { path: f.clone(), old: b.len(), new: new.len(), z: zs::compress_raw(&new, Some(id.unwrap_or(BANC_DICT)))? });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::{self as d, swap_plando as sp, Opts};

    const FIELD: &[&str] = &["7bab81982d26b4c9", "479738a3b5fff501", "50f4213734c82164", "4f7134199357b6ee", "32fd5d111bf9bb58", "71acdd9600d7c81a", "e9dd6bcf441a85ca"];
    const MEADOW: &[&str] = &["8d3cf72e76449973", "af6b9735aa20305f", "a86190c278339ea5", "55f595b17492b7c5", "317513dca107ff06", "dc0706d4fb6a8761", "fd28f541e45d1407", "10a52589516ead3b", "382a1526c27a22a5", "dd8b173dd2990084", "a1c69c80db0ff055", "4cd1a6a866b41ca8"];

    fn map(v: Vec<(&str, Node)>) -> Node {
        Node::Map(v.into_iter().map(|(k, n)| (k.to_string(), n)).collect())
    }

    fn actor(h: u64, g: &str, to: Option<u64>) -> Node {
        let mut v: Vec<(&str, Node)> = vec![("Gyaml", Node::Str(g.to_string())), ("Hash", Node::U64(h))];
        if let Some(t) = to {
            v.push(("Links", Node::Arr(vec![map(vec![("Dst", Node::U64(t)), ("Src", Node::U64(h))])])));
        }
        map(v)
    }

    fn ids(v: &[u64]) -> Node {
        Node::Arr(v.iter().map(|h| Node::U64(*h)).collect())
    }

    fn refs(v: &[u64]) -> Node {
        map(vec![("References", Node::Arr(v.iter().map(|h| map(vec![("Reference", Node::U64(*h))])).collect()))])
    }

    fn file(list: Vec<Node>, groups: &[&[u64]]) -> Byml {
        let g = || -> Node { Node::Arr(groups.iter().map(|v| ids(v)).collect()) };
        let a: Node = Node::Arr(groups.iter().map(|v| refs(v)).collect());
        Byml { root: map(vec![("Actors", Node::Arr(list)), ("AiGroups", a), ("FarDeleteGroups", g()), ("SimultaneousGroups", g())]), version: 7, big: false }
    }

    fn cast(g: &str) -> Vec<Node> {
        vec![
            actor(1, "Enemy_Keese", None),
            actor(2, g, Some(1)),
            actor(3, "Enemy_Scrub_Mad", None),
            actor(4, "Enemy_Scrub_Mad_Leaf", Some(3)),
            actor(5, "Enemy_Scrub_Business", None),
            actor(6, "Enemy_Scrub_Business_Leaf", Some(5)),
            actor(7, "Enemy_Scrub_Deku_Brothers", None),
            actor(8, "Enemy_Scrub_Deku_Leaf", Some(7)),
            actor(9, "NPC_Scrub_Deku_TargetPractice", None),
            actor(10, "Enemy_Scrub_Deku_Leaf", Some(9)),
            actor(11, "Obj_Sign", Some(1)),
        ]
    }

    #[test]
    fn a_changed_scrubs_leaf_goes_with_its_entries_and_every_other_leaf_stays() {
        for k in ["Enemy_Scrub_Mad_Leaf", "Enemy_Scrub_Deku_Leaf"] {
            let mut y: Byml = file(cast(k), &[&[1, 2], &[3, 4], &[1, 2, 11], &[5, 6], &[7, 8, 9, 10], &[11]]);
            assert_eq!(strip(&mut y, &HashSet::from([1])).unwrap(), [2]);
            let mut left: Vec<Node> = cast(k);
            left.remove(1);
            let mut want: Byml = file(left, &[&[3, 4], &[1, 11], &[5, 6], &[7, 8, 9, 10], &[11]]);
            let g: &mut Vec<Node> = want.root.get_mut("AiGroups").and_then(|l| l.as_arr_mut()).unwrap();
            g.insert(0, refs(&[1]));
            assert_eq!(y, want);
        }
    }

    #[test]
    fn no_changed_scrub_changes_nothing_and_a_second_link_to_the_leaf_is_refused() {
        let mut y: Byml = file(cast("Enemy_Scrub_Mad_Leaf"), &[&[1, 2]]);
        let was: Byml = y.clone();
        assert!(strip(&mut y, &HashSet::new()).unwrap().is_empty() && y == was);
        let mut l: Vec<Node> = cast("Enemy_Scrub_Mad_Leaf");
        l.push(actor(12, "Obj_Sign", Some(2)));
        assert!(strip(&mut file(l, &[&[1, 2]]), &HashSet::from([1])).is_err());
    }

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn uses(n: &Node, h: &HashSet<u64>) -> usize {
        match n {
            Node::Arr(v) => v.iter().map(|x| uses(x, h)).sum(),
            Node::Map(v) => v.iter().map(|x| uses(&x.1, h)).sum(),
            _ => usize::from(num(Some(n)).is_some_and(|x| h.contains(&x))),
        }
    }

    #[test]
    fn a_plando_of_nineteen_scrubs_takes_their_nineteen_leaves_and_changes_nothing_else() {
        let Some(mut rf) = real() else { return };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        assert!(stage(&mut rf, &none).unwrap().is_empty());
        let mut plan: Vec<sp::Entry> = Vec::new();
        for (m, l) in [("HyruleField_Adult", FIELD), ("SacredForestMeadow_Child", MEADOW)] {
            plan.extend(l.iter().map(|h| sp::Entry { map: Some(m.to_string()), hash: u64::from_str_radix(h, 16).unwrap(), kind: "Enemy_Keese".to_string(), at: None, yaw: None }));
        }
        let hit: HashSet<u64> = plan.iter().map(|e| e.hash).collect();
        let o: Opts = d::read(&crate::settings::Settings::default(), &mut Vec::new());
        let outs: Vec<Out> = d::stage_planned(&mut rf, &o, &none, "s", &plan, &mut Vec::new(), &mut false, false).unwrap();
        let (mut gone, mut lost): (usize, usize) = (0, 0);
        let maps: Vec<&Out> = outs.iter().filter(|x| x.path.ends_with(EXT)).collect();
        assert_eq!(maps.len(), 2);
        for x in maps {
            let was: Byml = rf.read_byml(&x.path).unwrap();
            let now: Byml = Byml::parse(&rf.zs.decompress(&x.z).unwrap()).unwrap();
            let leaves: HashSet<u64> = acts(&was).iter().filter(|a| held(a) && leads(a, |t| hit.contains(&t))).filter_map(hash_of).collect();
            assert!(uses(&was.root, &leaves) >= leaves.len() * 6 && uses(&now.root, &leaves) == 0, "{}", x.path);
            gone += leaves.len();
            let keep: Vec<&Node> = acts(&was).iter().filter(|a| !hash_of(a).is_some_and(|h| leaves.contains(&h))).collect();
            assert_eq!(keep.len(), acts(&now).len());
            for (a, b) in keep.into_iter().zip(acts(&now)) {
                if hash_of(a).is_some_and(|h| hit.contains(&h)) {
                    assert!(gyaml(b) == "Enemy_Keese" && hash_of(a) == hash_of(b));
                } else {
                    assert_eq!(a, b);
                }
            }
            let mut want: Byml = was.clone();
            strip(&mut want, &hit).unwrap();
            let Node::Map(v) = &want.root else { panic!() };
            for (k, n) in v.iter().filter(|e| e.0 != "Actors") {
                assert_eq!(Some(n), now.root.get(k), "{} {k}", x.path);
            }
            for k in GROUPS {
                let n = |y: &Byml| -> usize { y.root.get(k).and_then(|l| l.as_arr()).unwrap().len() };
                lost += n(&was) - n(&now);
            }
        }
        assert_eq!(gone, 19);
        println!("{gone} leaves gone, {lost} groups dropped");
    }
}
