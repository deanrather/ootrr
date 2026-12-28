use std::collections::{BTreeMap as BM, BTreeSet as BS};

use super::mix::{stone_area, Said};
use super::{area, area_in, item_text};
use crate::logic_items::ItemId;
use crate::search::{explore, Search};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::world::{LocId, Placement, World};

enum Target {
    Loc(&'static str),
    Region(&'static str),
}

const STONES: [(&str, Target); super::STONES] = [
    ("GOSSIP_DEATH_MOUNTAIN_CRATER_01", Target::Loc("DMC Gossip Stone")),
    ("GOSSIP_DEATH_MOUNTAIN_CRATER_02", Target::Loc("DMC Upper Grotto Gossip Stone")),
    ("GOSSIP_DEATH_MOUNTAIN_TRAIL_01", Target::Region("Kak Redead Grotto")),
    ("GOSSIP_DEATH_MOUNTAIN_TRAIL_02", Target::Loc("DMT Gossip Stone")),
    ("GOSSIP_DESERT_COLOSSUS_01", Target::Loc("Colossus Gossip Stone")),
    ("GOSSIP_DODONGO_CAVERN_01", Target::Loc("Dodongos Cavern Gossip Stone")),
    ("GOSSIP_GERUDO_VALLEY_01", Target::Loc("GV Gossip Stone")),
    ("GOSSIP_GORON_CITY_01", Target::Loc("GC Medigoron Gossip Stone")),
    ("GOSSIP_GORON_CITY_02", Target::Loc("GC Maze Gossip Stone")),
    ("GOSSIP_GRAVEYARD_01", Target::Loc("Graveyard Gossip Stone")),
    ("GOSSIP_HYRULE_CASTLE_01", Target::Loc("HC Malon Gossip Stone")),
    ("GOSSIP_HYRULE_CASTLE_02", Target::Loc("HC Rock Wall Gossip Stone")),
    ("GOSSIP_HYRULE_CASTLE_03", Target::Region("DMT Cow Grotto")),
    ("GOSSIP_HYRULE_FIELD_01", Target::Loc("HC Storms Grotto Gossip Stone")),
    ("GOSSIP_HYRULE_FIELD_02", Target::Region("HF Grotto Near Zora River")),
    ("GOSSIP_HYRULE_FIELD_03", Target::Region("HF Grotto South of LLR Tower")),
    ("GOSSIP_HYRULE_FIELD_04", Target::Loc("HF Cow Grotto Gossip Stone")),
    ("GOSSIP_HYRULE_MARKET_01", Target::Loc("ToT Gossip Stone (Left)")),
    ("GOSSIP_HYRULE_MARKET_02", Target::Loc("ToT Gossip Stone (Left-Center)")),
    ("GOSSIP_HYRULE_MARKET_03", Target::Loc("ToT Gossip Stone (Right-Center)")),
    ("GOSSIP_HYRULE_MARKET_04", Target::Loc("ToT Gossip Stone (Right)")),
    ("GOSSIP_KAKARIKO_VILLAGE_01", Target::Loc("Kak Open Grotto Gossip Stone")),
    ("GOSSIP_KOKIRI_FOREST_01", Target::Loc("KF Near LW Entrance Gossip Stone")),
    ("GOSSIP_KOKIRI_FOREST_02", Target::Region("SFM Storms Grotto")),
    ("GOSSIP_KOKIRI_FOREST_03", Target::Loc("KF Deku Tree Gossip Stone Right")),
    ("GOSSIP_KOKIRI_FOREST_04", Target::Loc("KF Deku Tree Gossip Stone Left")),
    ("GOSSIP_LAKE_HYLIA_01", Target::Loc("LH Lab Gossip Stone")),
    ("GOSSIP_LAKE_HYLIA_02", Target::Loc("LH Gossip Stone (Southwest)")),
    ("GOSSIP_LAKE_HYLIA_03", Target::Loc("LH Gossip Stone (Southeast)")),
    ("GOSSIP_LOST_WOOD_01", Target::Region("ZR Storms Grotto")),
    ("GOSSIP_LOST_WOOD_02", Target::Loc("LW Gossip Stone")),
    ("GOSSIP_SACRED_FOREST_MEADOW_01", Target::Loc("SFM Maze Gossip Stone (Upper)")),
    ("GOSSIP_SACRED_FOREST_MEADOW_02", Target::Loc("SFM Maze Gossip Stone (Lower)")),
    ("GOSSIP_SACRED_FOREST_MEADOW_03", Target::Loc("SFM Saria Gossip Stone")),
    ("GOSSIP_ZORA_DOMAIN_01", Target::Loc("ZD Gossip Stone")),
    ("GOSSIP_ZORA_FOUNTAIN_01", Target::Loc("ZF Jabu Gossip Stone")),
    ("GOSSIP_ZORA_FOUNTAIN_02", Target::Loc("ZF Fairy Gossip Stone")),
    ("GOSSIP_ZORA_RIVER_01", Target::Loc("ZR Near Grottos Gossip Stone")),
    ("GOSSIP_ZORA_RIVER_02", Target::Loc("ZR Open Grotto Gossip Stone")),
    ("GOSSIP_ZORA_RIVER_03", Target::Loc("ZR Near Domain Gossip Stone")),
];

#[derive(Default)]
pub struct Blocks {
    rows: Vec<(Said, BS<&'static str>)>,
}

impl Blocks {
    fn has(&self, h: &Said, label: &str) -> bool {
        self.rows.iter().any(|(s, ls)| s == h && ls.contains(label))
    }
}

fn reached(w: &World, place: &Placement) -> BS<&'static str> {
    let s: Search = explore(w, place, &[]);
    let open = |t: &Target| match t {
        Target::Loc(n) => w.loc(n).is_some_and(|l| s.loc_access(l)),
        Target::Region(n) => w.region(n).is_some_and(|r| s.region_reached(r, None)),
    };
    STONES.iter().filter(|(_, t)| open(t)).map(|(l, _)| *l).collect()
}

fn heroes(d: &Data, seed: &SeedFile, w: &World, place: &Placement) -> Vec<(LocId, String)> {
    let Ok(sp) = crate::spoiler::playthrough(w, place) else {
        return Vec::new();
    };
    let own: BM<String, &'static str> = area::atlas(w);
    let at = |l: LocId| {
        let n: &str = &w.locs[l].name;
        area_in(d, seed, n).or_else(|| own.get(n).map(|a| a.to_string())).map(|a| (l, a))
    };
    crate::spoiler::pivotal(w, place, &sp.required).into_iter().filter_map(at).collect()
}

pub fn blocks(d: &Data, seed: &SeedFile, hints: &[Said]) -> Blocks {
    if hints.is_empty() {
        return Blocks::default();
    }
    let seed: &SeedFile = &crate::key_rings::whole(seed);
    let Ok((w, place)) = crate::slice::starts::rebuild(d, seed) else {
        return Blocks::default();
    };
    let base: BS<&'static str> = reached(&w, &place);
    let hero: Vec<(LocId, String)> = if hints.iter().any(|h| matches!(h, Said::Hero(_))) { heroes(d, seed, &w, &place) } else { Vec::new() };
    let mut out: Blocks = Blocks::default();
    for h in hints {
        if out.rows.iter().any(|(s, _)| s == h) {
            continue;
        }
        let mut rest: Placement = place.clone();
        match h {
            Said::Item(x) => {
                let mut ids: BS<ItemId> = BS::new();
                for (loc, item) in &seed.placements {
                    if item_text(item) != x.item || area_in(d, seed, loc).as_deref() != Some(x.place.as_str()) {
                        continue;
                    }
                    ids.extend(w.item(item));
                    if let Some(l) = w.loc(loc) {
                        rest.item[l] = None;
                    }
                }
                for i in rest.item.iter_mut() {
                    *i = i.filter(|n| !ids.contains(n));
                }
            }
            Said::Hero(a) => {
                for (l, _) in hero.iter().filter(|(_, n)| n == a) {
                    rest.item[*l] = None;
                }
            }
            Said::Fool(_) | Said::Joke(_) => continue,
        }
        let left: BS<&'static str> = reached(&w, &rest);
        out.rows.push((h.clone(), base.difference(&left).copied().collect()));
    }
    out
}

fn augment(i: usize, fits: &[Vec<bool>], at: &mut [Option<usize>], seen: &mut [bool]) -> bool {
    if let Some(j) = (0..at.len()).find(|&j| fits[i][j] && at[j].is_none()) {
        at[j] = Some(i);
        return true;
    }
    for j in 0..at.len() {
        if !fits[i][j] || std::mem::replace(&mut seen[j], true) {
            continue;
        }
        if at[j].is_some_and(|k| augment(k, fits, at, seen)) {
            at[j] = Some(i);
            return true;
        }
    }
    false
}

fn matched(labels: &[String], hs: &[Said], blocks: &Blocks) -> Vec<Said> {
    let n: usize = hs.len();
    let fits: Vec<Vec<bool>> = hs.iter().map(|h| labels.iter().map(|l| !blocks.has(h, l)).collect()).collect();
    let mut at: Vec<Option<usize>> = (0..n).map(|i| fits[i][i].then_some(i)).collect();
    for i in 0..n {
        if !fits[i][i] {
            augment(i, &fits, &mut at, &mut vec![false; n]);
        }
    }
    let mut spare: std::vec::IntoIter<usize> = (0..n).filter(|i| !at.contains(&Some(*i))).collect::<Vec<usize>>().into_iter();
    at.iter().filter_map(|x| x.or_else(|| spare.next())).map(|i| hs[i].clone()).collect()
}

pub fn assign(labels: &[String], hints: &[Said], blocks: &Blocks) -> Vec<Said> {
    let hs: Vec<Said> = hints.iter().cycle().take(labels.len()).cloned().collect();
    let mut hs: Vec<Said> = matched(labels, &hs, blocks);
    let n: usize = hs.len();
    let clash = |hs: &[Said], i: usize| (0..n).any(|k| k != i && hs[k] == hs[i] && stone_area(&labels[k]) == stone_area(&labels[i]));
    for i in 0..n {
        if !clash(&hs, i) {
            continue;
        }
        for j in 0..n {
            if hs[j] == hs[i] || blocks.has(&hs[i], &labels[j]) || blocks.has(&hs[j], &labels[i]) {
                continue;
            }
            hs.swap(i, j);
            if !clash(&hs, i) && !clash(&hs, j) {
                break;
            }
            hs.swap(i, j);
        }
    }
    hs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hints::{pick, spread, Hint};
    use crate::settings::{Settings, Value};
    use crate::slice::generate::{generate_data, GenOpts};

    fn labels() -> Vec<String> {
        STONES.iter().map(|(l, _)| l.to_string()).collect()
    }

    fn seed_of(d: &Data, set: &[(&str, Value)], name: &str) -> SeedFile {
        let mut s: Settings = Settings::default();
        for (k, v) in set {
            s.set(k, v.clone()).unwrap();
        }
        let s: Settings = s.finish().unwrap();
        SeedFile::parse(&generate_data(d, &s, name, &GenOpts::default()).unwrap().seed_file.to_text()).unwrap()
    }

    fn shared_area(ls: &[String], hs: &[Said]) -> usize {
        (0..hs.len()).filter(|&i| (0..i).any(|k| hs[i] == hs[k] && stone_area(&ls[i]) == stone_area(&ls[k]))).count()
    }

    fn sorted(hs: &[Said]) -> Vec<String> {
        let mut v: Vec<String> = hs.iter().map(Said::text).collect();
        v.sort();
        v
    }

    #[test]
    fn feat_every_gossip_label_resolves_in_world_with_and_without_grotto_shuffle() {
        let d: Data = Data::load().unwrap();
        for on in [false, true] {
            let seed: SeedFile = seed_of(&d, &[(crate::grotto_shuffle::SETTING, Value::Bool(on))], "stone table");
            let (w, _): (World, Placement) = crate::slice::starts::rebuild(&d, &seed).unwrap();
            for (l, t) in &STONES {
                match t {
                    Target::Loc(n) => assert!(w.loc(n).is_some(), "{l}: {n}, grotto shuffle {on}"),
                    Target::Region(n) => assert!(w.region(n).is_some(), "{l}: {n}, grotto shuffle {on}"),
                }
            }
        }
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("label check skipped, no RomFS");
            return;
        }
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let raw: Vec<u8> = rf.read_zs("Mals/USen.Product.110.sarc.zs").unwrap();
        let es: Vec<crate::sarc::Entry> = crate::sarc::parse(&raw).unwrap();
        let m: crate::msbt::Msbt = crate::msbt::parse(&crate::sarc::get(&es, crate::hints::FILE).unwrap().data).unwrap();
        assert_eq!(crate::hints::labels(&m), labels());
    }

    #[test]
    fn feat_prereq_gated_stone_never_hints_its_own_prerequisite_when_other_stone_exists() {
        let d: Data = Data::load().unwrap();
        let ls: Vec<String> = labels();
        let gated: usize = ls.iter().position(|l| l == "GOSSIP_DEATH_MOUNTAIN_CRATER_01").unwrap();
        let open: usize = ls.iter().position(|l| l == "GOSSIP_KOKIRI_FOREST_03").unwrap();
        let put: BM<String, String> = [("Dodongos Cavern Bomb Bag Chest".to_string(), "Bomb Bag".to_string())].into_iter().collect();
        let seed: SeedFile = SeedFile::new("bomb stone", &Settings::default(), &d.scan.game, put).unwrap();
        let bombs: Said = Said::Item(Hint { item: item_text("Bomb Bag"), place: "Dodongo's Cavern".to_string() });
        let mut hs: Vec<Said> = crate::hints::jokes::LINES.iter().cycle().take(ls.len()).map(|t| Said::Joke(t)).collect();
        hs[gated] = bombs.clone();
        hs[open] = bombs.clone();
        let b: Blocks = blocks(&d, &seed, &hs);
        assert!(b.has(&bombs, &ls[gated]));
        assert!(!b.has(&bombs, &ls[open]));
        assert_eq!(spread(&ls, &hs)[gated], bombs);
        let got: Vec<Said> = assign(&ls, &hs, &b);
        let at: Vec<usize> = (0..got.len()).filter(|i| got[*i] == bombs).collect();
        assert_eq!(at.len(), 2);
        assert!(at.contains(&open) && !at.contains(&gated), "{at:?}");
        assert!(at.iter().all(|i| !b.has(&bombs, &ls[*i])), "{at:?}");
        assert_eq!(shared_area(&ls, &got), 0);
        assert_eq!(sorted(&got), sorted(&hs));
    }

    #[test]
    fn feat_prereq_assignment_falls_back_cleanly_when_all_stones_forbid_hint() {
        let ls: Vec<String> = labels();
        let all: BS<&'static str> = STONES.iter().map(|(l, _)| *l).collect();
        let hs: Vec<Said> = (0..ls.len()).map(|n| Said::Hero(format!("Area {}", n / 2))).collect();
        let one: Blocks = Blocks { rows: vec![(hs[0].clone(), all.clone())] };
        let every: Blocks = Blocks { rows: hs.iter().map(|h| (h.clone(), all.clone())).collect() };
        let tight: Blocks = Blocks { rows: hs[..8].iter().map(|h| (h.clone(), all.iter().copied().filter(|l| *l != ls[9] && *l != ls[30]).collect())).collect() };
        for b in [&one, &every, &tight] {
            let got: Vec<Said> = assign(&ls, &hs, b);
            assert_eq!(got.len(), ls.len());
            assert_eq!(sorted(&got), sorted(&hs));
        }
        let got: Vec<Said> = assign(&ls, &hs, &tight);
        for i in [9, 30] {
            assert!(hs[..8].contains(&got[i]), "{:?} took a stone only the blocked hints can use", got[i]);
        }
    }

    #[test]
    fn feat_moving_copies_apart_never_puts_a_hint_on_a_stone_it_is_useless_on() {
        let ls: Vec<String> = labels();
        let (a, b): (usize, usize) = (24, 25);
        assert_eq!(stone_area(&ls[a]), stone_area(&ls[b]));
        let mut hs: Vec<Said> = (0..ls.len()).map(|n| Said::Hero(format!("Area {n}"))).collect();
        hs[b] = hs[a].clone();
        let first: BS<&'static str> = STONES[..20].iter().map(|(l, _)| *l).collect();
        let bl: Blocks = Blocks { rows: vec![(hs[a].clone(), first), (hs[20].clone(), [STONES[a].0].into_iter().collect())] };
        let got: Vec<Said> = assign(&ls, &hs, &bl);
        assert!((0..ls.len()).all(|i| !bl.has(&got[i], &ls[i])), "{got:?}");
        assert_eq!(shared_area(&ls, &got), 0);
        assert_eq!(sorted(&got), sorted(&hs));
    }

    #[test]
    fn feat_a_built_mod_shows_the_hints_dealt_around_the_blocked_stones() {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !root.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS");
            return;
        }
        let d: Data = Data::load().unwrap();
        let ls: Vec<String> = labels();
        let seed: SeedFile = seed_of(&d, &[("shuffle_chests", Value::s("all"))], "self hints 1");
        let hs: Vec<Said> = pick(&d, &seed, ls.len()).unwrap();
        let want: Vec<Said> = assign(&ls, &hs, &blocks(&d, &seed, &hs));
        assert_ne!(want, spread(&ls, &hs));
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let outs: Vec<crate::staging::Out> = crate::hints::stage(&mut rf, &d, &seed, true, &[], &crate::npc_hints::Opts::default()).unwrap();
        let mut files: usize = 0;
        for o in outs.iter().filter(|o| o.path.starts_with("Mals/")) {
            let es: Vec<crate::sarc::Entry> = crate::sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let m: crate::msbt::Msbt = crate::msbt::parse(&crate::sarc::get(&es, crate::hints::FILE).unwrap().data).unwrap();
            for (l, h) in ls.iter().zip(&want) {
                assert_eq!(crate::msbt::to_markup(&m.text(l).unwrap()), crate::hints::markup(&h.text()).unwrap(), "{} {l}", o.path);
            }
            files += 1;
        }
        assert_eq!(files, crate::hints::languages(&rf).unwrap().len());
    }

    #[test]
    fn feat_an_unbeatable_seed_blocks_no_way_of_the_hero_hint_and_still_fills_every_stone() {
        let d: Data = Data::load().unwrap();
        let ls: Vec<String> = labels();
        let mut seed: SeedFile = seed_of(&d, &[], "unbeatable stones");
        for v in seed.placements.values_mut() {
            *v = "Rupees (5)".to_string();
        }
        let (w, place): (World, Placement) = crate::slice::starts::rebuild(&d, &seed).unwrap();
        assert!(crate::spoiler::playthrough(&w, &place).is_err());
        let hs: Vec<Said> = vec![Said::Hero("Kokiri Forest".to_string()), Said::Joke("Behind you.")];
        let b: Blocks = blocks(&d, &seed, &hs);
        assert!(ls.iter().all(|l| !b.has(&hs[0], l)));
        assert_eq!(assign(&ls, &hs, &b).len(), ls.len());
    }

    fn useless(d: &Data, seed: &SeedFile, w: &World, place: &Placement, h: &Said) -> BS<&'static str> {
        let mut rest: Placement = place.clone();
        for l in 0..w.locs.len() {
            let Some(i) = place.get(l) else {
                continue;
            };
            let gone: bool = match h {
                Said::Item(x) => item_text(&w.items.names[i]) == x.item,
                Said::Hero(a) => {
                    let mut one: Placement = place.clone();
                    one.item[l] = None;
                    area_in(d, seed, &w.locs[l].name).as_deref() == Some(a.as_str()) && !explore(w, &one, &[]).won()
                }
                Said::Fool(_) | Said::Joke(_) => false,
            };
            if gone {
                rest.item[l] = None;
            }
        }
        let left: BS<&'static str> = reached(w, &rest);
        reached(w, place).into_iter().filter(|l| !left.contains(l)).collect()
    }

    #[test]
    fn feat_generated_seeds_have_zero_prereq_self_hints() {
        let d: Data = Data::load().unwrap();
        let ls: Vec<String> = labels();
        let chests: (&str, Value) = ("shuffle_chests", Value::s("all"));
        let holes: (&str, Value) = (crate::grotto_shuffle::SETTING, Value::Bool(true));
        let souls: (&str, Value) = (crate::enemy_souls::SETTING, Value::Bool(true));
        let sets: [Vec<(&str, Value)>; 6] = [vec![], vec![chests.clone()], vec![holes.clone()], vec![chests.clone(), souls.clone()], vec![chests.clone(), holes.clone()], vec![chests, holes, souls]];
        let mut before: usize = 0;
        for (n, set) in sets.iter().enumerate() {
            let seed: SeedFile = seed_of(&d, set, &format!("self hints {n}"));
            let (w, place): (World, Placement) = crate::slice::starts::rebuild(&d, &seed).unwrap();
            let hs: Vec<Said> = pick(&d, &seed, ls.len()).unwrap();
            let b: Blocks = blocks(&d, &seed, &hs);
            let got: Vec<Said> = assign(&ls, &hs, &b);
            let bad = |v: &[Said]| {
                let mut out: Vec<String> = Vec::new();
                for (i, h) in v.iter().enumerate() {
                    if useless(&d, &seed, &w, &place, h).contains(ls[i].as_str()) {
                        out.push(format!("{}: {}", ls[i], h.text()));
                    }
                }
                out
            };
            let (old, new): (Vec<String>, Vec<String>) = (bad(&spread(&ls, &hs)), bad(&got));
            println!("seed {n}: {} self hints before, {} after, {} copies in one area", old.len(), new.len(), shared_area(&ls, &got));
            before += old.len();
            assert!(new.is_empty(), "seed {n}: {new:?}");
            assert_eq!(shared_area(&ls, &got), 0, "seed {n}");
            assert_eq!(sorted(&got), sorted(&hs), "seed {n}");
        }
        assert!(before > 0, "no seed hinted a stone's own prerequisite without the blocks");
    }
}
