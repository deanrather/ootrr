use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::ap::saved;
use crate::byml::{Byml, Node};
use crate::difficulty::ambush::fresh;
use crate::difficulty::extras::raw;
use crate::difficulty::gates::id_for;
use crate::difficulty::saved_flags::logic_set;
use crate::enemy_insanity::give::retitle;
use crate::enemy_insanity::scene::{one_input, AND, LATCH};
use crate::error::{Error as E, Res};
use crate::gerudo_card::multi_node;
use crate::murmur::murmur3_32;
use crate::placement::hash_of;
use crate::pot_slice::twin::logic::{unused, ACTOR, BOOL, CREATE, DEAD, GRAPH, NAME, STR};
use crate::pot_slice::twin::place::{claimed, group};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::slice::skull_edit::SKULL;
use crate::staging::{Out, BANC_DICT};
use crate::zs;

const SEED: &str = "ootrr bean gold";
const BASE: &str = "Gimmick_BeanGold";
const ALIVE: &str = "Logic_Alive";

pub const PATCHES: [(&str, &str, u64); 10] = [
    ("KokiriForest", "KokiriForest", 9623998892552467148),
    ("LostWood01", "LostWood", 17796658857969527112),
    ("LostWood02", "LostWood", 9333354743976439033),
    ("Graveyard", "Graveyard", 16798263777516949500),
    ("DeathMountainTrail", "DeathMountainTrail", 17425319789138387506),
    ("DeathMountainCrater", "DeathMountainCrater", 6397182598322965076),
    ("ZoraRiver", "ZoraRiver", 12370559827741970774),
    ("LakeHylia", "HyruleField", 7014193622407727514),
    ("GerudoValley", "GerudoValley", 8326970197618554626),
    ("DesertColossus", "DesertColossus", 234735562946824289),
];

pub fn flag(patch: &str) -> String {
    format!("OOTRR_BeanGold_{patch}")
}

pub fn flags() -> Vec<String> {
    PATCHES.iter().map(|p| flag(p.0)).collect()
}

pub fn map_file(map: &str) -> String {
    format!("Banc/{map}/{map}_Child_Static.bcett.byml.zs")
}

fn names(map: &str) -> (String, String) {
    let n: String = format!("{BASE}_{:04x}", murmur3_32(format!("{SEED} {map}").as_bytes(), 0) & 0xffff);
    (format!("Logic/Module/{BASE}/{n}.logic.module.ain"), format!("Logic/{n}.logic.module.ainb"))
}

pub fn sources() -> Vec<String> {
    PATCHES.iter().map(|p| map_file(p.1)).chain([GRAPH.to_string()]).collect()
}

fn watch(a: &mut Ainb, id: &str, flag: &str) -> Res<()> {
    unused(a, id)?;
    let zero: Vec<u8> = 0u32.to_le_bytes().to_vec();
    let name: Vec<u8> = a.pool.add(id).to_le_bytes().to_vec();
    let seed: String = format!("{SEED} {id}");
    let mut s: Spec = Spec::node(ACTOR, &seed).prop(STR, NAME, name).idle(BOOL, CREATE, 1u32.to_le_bytes().to_vec());
    s = s.idle(BOOL, "Logic_Delete", zero.clone()).idle(BOOL, "RespawnTrigger", zero).out(BOOL, DEAD).out(BOOL, ALIVE);
    s.role = QUERY;
    let skull: usize = a.add_node(&s)?;
    let seen: usize = one_input(a, LATCH, &format!("{seed} seen"), skull, 1)?;
    let beaten: usize = multi_node(a, AND, &format!("{seed} beaten"), &[(seen, 1), (skull, 0)])?;
    logic_set(a, flag, &format!("{seed} set"), beaten, 1)?;
    Ok(())
}

fn build(template: &[u8], path: &str, members: &[(String, String)]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(template)?;
    retitle(&mut a, path);
    for (id, flag) in members {
        watch(&mut a, id, flag)?;
    }
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("bean patches: {path} does not check out: {}", bad.join(", "))));
    }
    let out: Vec<u8> = a.write()?;
    if Ainb::parse(&out)?.write()? != out {
        return Err(E::Msg(format!("bean patches: {path} does not read back")));
    }
    Ok(out)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut maps: BM<&str, Vec<(&str, u64)>> = BM::new();
    for (patch, map, h) in PATCHES {
        maps.entry(map).or_default().push((patch, h));
    }
    let template: Vec<u8> = rf.read(GRAPH)?;
    let mut outs: Vec<Out> = Vec::new();
    for (map, patches) in maps {
        let file: String = map_file(map);
        let (b, dict): (Vec<u8>, Option<u32>) = raw(rf, have, &file)?;
        let mut y: Byml = Byml::parse(&b)?;
        let here: BS<u64> = y.root.get("Actors").and_then(Node::as_arr).unwrap_or(&[]).iter().filter_map(hash_of).collect();
        let mut taken: Vec<String> = Vec::new();
        let mut refs: Vec<(String, u64)> = Vec::new();
        let mut members: Vec<(String, String)> = Vec::new();
        for (patch, h) in patches {
            if !here.contains(&h) {
                return Err(E::Msg(format!("bean patches: the Gold Skulltula of {patch} is not in {file}")));
            }
            if claimed(&y, h) {
                return Err(E::Msg(format!("bean patches: the Gold Skulltula of {patch} is already in a logic group")));
            }
            let id: String = id_for(SKULL, &format!("{SEED} {patch}"), &taken);
            taken.push(id.clone());
            refs.push((id.clone(), h));
            members.push((id, flag(patch)));
        }
        let (module, path): (String, String) = names(map);
        if rf.has(&path)? || have(&path).is_some() {
            return Err(E::Msg(format!("bean patches: {path} is already there")));
        }
        group(&mut y, fresh(&[b.as_slice()], &format!("{SEED} {map} group")), &module, &refs)?;
        let new: Vec<u8> = y.write()?;
        outs.push(Out { path: file, old: b.len(), new: new.len(), z: zs::compress_raw(&new, Some(dict.unwrap_or(BANC_DICT)))? });
        let z: Vec<u8> = build(&template, &path, &members)?;
        outs.push(Out { path, old: 0, new: z.len(), z });
    }
    Ok(outs)
}

pub fn worked(rf: &mut Romfs, pk: &crate::modpack::Pack, late: &mut Vec<Out>) -> Res<()> {
    let outs: Vec<Out> = crate::staging::with_staged(&pk.work.join("romfs"), |disk| {
        let have = |p: &str| -> Option<Vec<u8>> { late.iter().rev().find(|x| x.path == p).map(|x| x.z.clone()).or_else(|| disk(p)) };
        stage(rf, &have)
    })?;
    crate::difficulty::merge(late, outs);
    Ok(())
}

pub fn stage_flags(rf: &mut Romfs, more: &mut Vec<Out>) -> Res<()> {
    crate::dungeon_grant::merge(rf, more, crate::chest_slot::LIST, |raw| {
        let mut y: Byml = Byml::parse(raw)?;
        saved::add_bools(&mut y, &flags())?;
        y.write()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::Input;
    use crate::difficulty::saved_flags::LOGIC_SET;
    use crate::pot_slice::twin::logic::{DRIVE, FLAG};
    use crate::pot_slice::twin::place::{claim, Claim, PRESENCE};

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Romfs::open(&p).ok()
    }

    fn link(a: &Ainb, i: usize, name: &str) -> (usize, i16) {
        let x: Input = a.input(BOOL, a.find_in(i, BOOL, name).unwrap()).unwrap();
        (usize::try_from(x.src).unwrap(), x.plug)
    }

    fn links(a: &Ainb, i: usize) -> Vec<(usize, u16)> {
        let x: Input = a.input(BOOL, a.find_in(i, BOOL, "BoolMulti").unwrap()).unwrap();
        let start: usize = usize::try_from(-100 - i32::from(x.src)).unwrap();
        (start..start + usize::try_from(x.plug).unwrap())
            .map(|k| {
                let b: &[u8] = &a.multi[k * 8..k * 8 + 4];
                (usize::from(u16::from_le_bytes([b[0], b[1]])), u16::from_le_bytes([b[2], b[3]]))
            })
            .collect()
    }

    fn wired(a: &Ainb) -> Vec<(String, String)> {
        let sets: Vec<usize> = a.find_els(LOGIC_SET).into_iter().filter(|&i| a.in_str(i, FLAG).is_some_and(|f| f.starts_with("OOTRR_BeanGold_"))).collect();
        sets.into_iter()
            .map(|i| {
                let (both, yes): (usize, i16) = link(a, i, DRIVE);
                assert_eq!((a.el_name(both), yes), (AND, 1));
                let srcs: Vec<(usize, u16)> = links(a, both);
                let [(seen, 1), (skull, 0)] = srcs.as_slice() else { panic!("{srcs:?}") };
                assert_eq!((a.el_name(*seen), a.el_name(*skull)), (LATCH, ACTOR));
                assert_eq!(link(a, *seen, "BoolMulti"), (*skull, 1));
                let outs: Vec<&str> = (0..2).map(|j| a.s(a.out_word(*skull, BOOL, j).unwrap() & 0x3fff_ffff)).collect();
                assert_eq!(outs, [DEAD, ALIVE]);
                (a.prop_str(*skull, NAME).unwrap().to_string(), a.in_str(i, FLAG).unwrap().to_string())
            })
            .collect()
    }

    #[test]
    fn feat_beating_each_bean_patch_gold_skulltula_sets_its_own_flag() {
        let Some(mut rf) = real() else { return };
        let outs: Vec<Out> = stage(&mut rf, &|_| None).unwrap();
        assert_eq!(outs.len(), 18);
        for (patch, map, h) in PATCHES {
            let file: String = map_file(map);
            let was: Byml = rf.read_byml(&file).unwrap();
            let z: &[u8] = &outs.iter().find(|o| o.path == file).unwrap().z;
            let y: Byml = Byml::parse(&rf.zs.decompress(z).unwrap()).unwrap();
            assert_eq!(was.root.get("Actors"), y.root.get("Actors"), "{map}");
            let a: &Node = y.root.get("Actors").and_then(Node::as_arr).unwrap().iter().find(|a| hash_of(a) == Some(h)).unwrap();
            assert_eq!(a.get("Gyaml").and_then(Node::as_str), Some(SKULL), "{patch}");
            assert!(crate::difficulty::enemy_presence::in_soil(a), "{patch}");
            let soil: &str = a.get(PRESENCE).and_then(|p| p.get("FlagName")).and_then(Node::as_str).unwrap();
            let want: &str = if patch == "ZoraRiver" { "ZoraRiver02" } else { patch };
            assert_eq!(soil, format!("Gimmick_MagicBeanSoil_{want}"));
            let c: Claim = claim(&y, h).unwrap();
            let (module, path): (String, String) = names(map);
            assert_eq!(c.module, module);
            let g: Ainb = Ainb::parse(&outs.iter().find(|o| o.path == path).unwrap().z).unwrap();
            assert!(audit(&g).is_empty());
            let hits: Vec<(String, String)> = wired(&g).into_iter().filter(|w| w.0 == c.id).collect();
            assert_eq!(hits, [(c.id, flag(patch))], "{patch}");
            assert_eq!(wired(&g).len(), PATCHES.iter().filter(|p| p.1 == map).count(), "{map}");
        }
    }

    #[test]
    fn a_map_that_is_already_wired_is_refused() {
        let Some(mut rf) = real() else { return };
        let outs: Vec<Out> = stage(&mut rf, &|_| None).unwrap();
        let have = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        assert!(stage(&mut rf, &have).unwrap_err().to_string().contains("already in a logic group"));
    }

    #[test]
    fn feat_the_ten_flags_are_saved_and_added_before_threads_of_time_checks_them() {
        let at = |name: &str| -> usize { crate::slice::stages::STAGES.iter().position(|s| s.0 == name).unwrap() };
        assert!(at("bean patch flags") < at("threads of time keys"));
        let Some(mut rf) = real() else { return };
        let mut more: Vec<Out> = Vec::new();
        stage_flags(&mut rf, &mut more).unwrap();
        let [o] = more.as_slice() else { panic!("{} files", more.len()) };
        assert_eq!(o.path, crate::chest_slot::LIST);
        let y: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
        let bools: &[Node] = y.root.get("Data").and_then(|d| d.get("Bool")).and_then(Node::as_arr).unwrap();
        assert!(flags().iter().all(|f| bools.contains(&saved::row(f))));
        let need: BS<String> = crate::required::list(&crate::slice::data::Data::load().unwrap()).into_iter().collect();
        for s in sources() {
            assert!(rf.has(&s).unwrap() && need.contains(&s), "{s}");
        }
    }
}
