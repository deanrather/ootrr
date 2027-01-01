use std::f32::consts::FRAC_PI_2;
use std::path::Path as P;

use super::rewards;
use crate::byml::{Byml, Node};
use crate::difficulty::ambush::{actor, euler, fresh};
use crate::error::{Error as E, Res};
use crate::hints::{markup, FILE};
use crate::msbt::{self, Msbt};
use crate::qol::owl::file;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::staging::{edit_staged, Out};

pub const KIND: &str = "Obj_GossipStone_A_01";

pub struct Stone {
    pub label: &'static str,
    pub item: &'static str,
    pub dir: &'static str,
    pub maps: &'static [&'static str],
    pub at: [f32; 3],
    pub yaw: f32,
}

pub const STONES: [Stone; 4] = [
    Stone { label: "OOTRR_REWARD_EMERALD", item: "Kokiri Emerald", dir: "KokiriForest", maps: &["KokiriForest_Child", "KokiriForest_Adult"], at: [80.0, 114.79, -33.0], yaw: -FRAC_PI_2 },
    Stone { label: "OOTRR_REWARD_WATER", item: "Water Medallion", dir: "WaterTemple", maps: &["WaterTemple"], at: [22.43, 101.0, -4.41], yaw: FRAC_PI_2 },
    Stone {
        label: "OOTRR_REWARD_SHADOW",
        item: "Shadow Medallion",
        dir: "KakarikoVillage",
        maps: &["KakarikoVillage_Child", "KakarikoVillage_Adult", "KakarikoVillage_Adult_Alternative"],
        at: [-44.5, 96.63, 44.3],
        yaw: -FRAC_PI_2,
    },
    Stone { label: "OOTRR_REWARD_SPIRIT", item: "Spirit Medallion", dir: "SpiritTemple", maps: &["SpiritTemple"], at: [-10.5, 103.28, -22.0], yaw: 0.34 },
];

pub fn sources() -> Vec<String> {
    STONES.iter().flat_map(|s| s.maps.iter().map(|m| file(s.dir, m))).collect()
}

pub fn lines(d: &Data, seed: &SeedFile) -> Res<Vec<(&'static str, String)>> {
    let told = |s: &Stone| rewards::stone_line(d, seed, s.item).ok_or_else(|| E::Msg(format!("reward stones: the {} lies nowhere", s.item)));
    STONES.iter().map(|s| Ok((s.label, markup(&told(s)?)?))).collect()
}

pub fn add_lines(raw: &[u8], lines: &[(&'static str, String)]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let mut m: Msbt = msbt::parse(&sarc::get(&es, FILE).ok_or(E::Format("reward stones: the language archive has no gossip stone text"))?.data)?;
    for (label, text) in lines {
        if !m.put_markup(label, text)? {
            return Err(E::Msg(format!("reward stones: {label} is already there")));
        }
    }
    sarc::set(&mut es, FILE, m.write()?);
    sarc::write(&es)
}

pub fn place(raw: &[u8], s: &Stone, map: &str) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let acts: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()).ok_or_else(|| E::Msg(format!("reward stones: {map} has no actor list")))?;
    if acts.iter().any(|a| a.get("Name").and_then(|n| n.as_str()) == Some(s.label)) {
        return Err(E::Msg(format!("reward stones: {map} already holds {}", s.label)));
    }
    let mut a: Node = actor(KIND, fresh(&[raw], &format!("{} {map}", s.label)), s.at, euler(0.0, s.yaw));
    a.set("Name", Node::Str(s.label.to_string()));
    acts.push(a);
    y.write()
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, work: &P) -> Res<()> {
    for s in &STONES {
        for m in s.maps {
            edit_staged(rf, more, work, &file(s.dir, m), true, |raw| place(raw, s, m))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc_hints::rewards::tests::{seed, SPREAD};
    use crate::settings::Value;
    use std::collections::BTreeSet as BS;
    use std::path::PathBuf as PB;

    fn romfs() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn npc_seed() -> SeedFile {
        seed(&[(rewards::SETTING, Value::s("npc"))], &SPREAD)
    }

    #[test]
    fn every_language_gains_the_four_lines_and_keeps_the_forty() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let ls: Vec<(&str, String)> = lines(&Data::load().unwrap(), &npc_seed()).unwrap();
        for f in crate::hints::languages(&rf).unwrap() {
            let raw: Vec<u8> = rf.read_zs(&f).unwrap();
            let out: Vec<u8> = add_lines(&raw, &ls).unwrap();
            let es: Vec<Entry> = sarc::parse(&out).unwrap();
            let m: Msbt = msbt::parse(&sarc::get(&es, FILE).unwrap().data).unwrap();
            assert_eq!(crate::hints::labels(&m).len(), crate::hints::STONES, "{f}");
            for (l, t) in &ls {
                assert_eq!(&msbt::to_markup(&m.text(l).unwrap()), t, "{f} {l}");
            }
            assert!(add_lines(&out, &ls).is_err());
        }
    }

    #[test]
    fn each_map_gains_one_named_stone_with_its_own_hash_and_no_links() {
        let Some(mut rf) = romfs() else {
            return;
        };
        for s in &STONES {
            for m in s.maps {
                let raw: Vec<u8> = rf.read_zs(&file(s.dir, m)).unwrap();
                let before: Byml = Byml::parse(&raw).unwrap();
                let out: Vec<u8> = place(&raw, s, m).unwrap();
                let after: Byml = Byml::parse(&out).unwrap();
                let (a, b): (&[Node], &[Node]) = (before.root.get("Actors").unwrap().as_arr().unwrap(), after.root.get("Actors").unwrap().as_arr().unwrap());
                assert_eq!(b.len(), a.len() + 1, "{m}");
                assert_eq!(&b[..a.len()], a, "{m}");
                let n: &Node = b.last().unwrap();
                assert_eq!(n.get("Gyaml").and_then(|x| x.as_str()), Some(KIND));
                assert_eq!(n.get("Name").and_then(|x| x.as_str()), Some(s.label));
                assert!(n.get("Links").is_none() && n.get("Presence").is_none() && n.get("Dynamic").is_none(), "{m}");
                for k in ["Hash", "SRTHash"] {
                    let all: BS<String> = a.iter().filter_map(|x| x.get(k)).map(|x| format!("{x:?}")).collect();
                    assert!(!all.contains(&format!("{:?}", n.get(k).unwrap())), "{m} {k}");
                }
                assert!(place(&out, s, m).is_err());
            }
        }
    }

    #[test]
    fn the_stones_speak_without_the_mask_while_gossip_hints_are_off() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        for (mode, want) in [("npc", 1), ("altar", 0), ("gossip", 0)] {
            let s: SeedFile = seed(&[(rewards::SETTING, Value::s(mode))], &SPREAD);
            let o: crate::npc_hints::Opts = crate::npc_hints::read(&s.settings().unwrap().settings, false, &mut Vec::new());
            let outs: Vec<Out> = crate::hints::stage(&mut rf, &d, &s, false, &[], &o).unwrap();
            assert_eq!(outs.iter().filter(|x| x.path.contains("GossipStone")).count(), want, "{mode}");
        }
    }

    #[test]
    fn a_package_build_reads_every_map_that_gains_a_stone() {
        let l: Vec<String> = crate::required::list(&Data::load().unwrap());
        assert_eq!(sources().len(), 7);
        for f in sources() {
            assert!(l.contains(&f), "missing {f}");
        }
    }
}
