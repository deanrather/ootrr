use std::collections::BTreeSet;

use crate::bfevfl::{Bf, Case, Cont, Event, Flow, Kind, Val};
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt};
use crate::prize_games::{self, Line};
use crate::prize_text::{self, Job};
use crate::romfs::Romfs;
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::staging::Out;

pub type Bags = &'static [&'static str];

pub const SHORT: &str = "10 rupees";
const MARK: &str = "_OOTRR_Short";
const EVENT: &str = "OOTRR_PrizeBag";
pub const SHORT_SHOWN: &str = "5 rupees";
pub const SHOWN: [&str; 1] = [crate::flow_extra::frogs::BUG];

pub fn short(spot: &str) -> &'static str {
    if SHOWN.contains(&spot) { SHORT_SHOWN } else { SHORT }
}

pub const FLOWS: [(&str, &str); 23] = [
    ("MiniGame_BombchuBowling", prize_games::BOWL),
    ("MiniGame_HitTarget", prize_games::GALLERY),
    ("MiniGame_HitTarget", prize_games::KAK_GALLERY),
    ("MiniGame_SequentialChoiceTreasure", prize_games::CHESTS),
    ("Minigame_HorsebackArchery", prize_games::ARCHERY),
    ("MiniGame_Fishing", prize_games::FISHING),
    ("MiniGame_FrogTenors", prize_games::FROGS),
    ("MiniGame_Diving", prize_games::DIVING),
    ("Npc_Hylia_048_BottleShop", prize_games::POES),
    ("Minigame_CatchCucco", prize_games::ANJU),
    ("Npc_Goron_006_Child", prize_games::GORON),
    ("SageOfFire", prize_games::FIRE_SAGE),
    ("Npc_Goron_DaruniaJr_Adult", prize_games::DARUNIA_SON),
    ("Npc_Hylia_Dampe_001", prize_games::TOUR),
    ("Npc_Hylia_Dampe_001.110", prize_games::TOUR),
    ("Npc_Hylia_029", prize_games::SKULL_FIRST),
    ("Npc_Hylia_028", prize_games::SKULL_SECOND),
    ("Npc_Hylia_027", prize_games::SKULL_THIRD),
    ("Npc_Hylia_026", prize_games::SKULL_FOURTH),
    ("Npc_Gerudo_004", prize_games::GATE_GUARD),
    ("Npc_Gerudo_009", prize_games::TRAINING),
    ("Minigame_FindOutCucco", prize_text::TALON),
    ("MiniGame_DampeRace", prize_text::DAMPE),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fork {
    pub file: &'static str,
    pub key: &'static str,
    pub asks: Vec<Bags>,
}

pub fn bags(d: &Data, _spot: &str, item: &str) -> Option<Bags> {
    d.item(item).and_then(|i| i.actor.as_deref()).and_then(crate::progressive::bags_of)
}

pub fn brings(d: &Data, item: &str, bags: Bags) -> bool {
    let Some(i) = d.item(item) else {
        return false;
    };
    let given: Vec<&String> = if i.tiers.is_empty() { i.actor.iter().collect() } else { i.tiers.iter().collect() };
    !given.is_empty() && given.iter().all(|a| bags.contains(&a.as_str()) || crate::starter_bags::bag_for(a).is_some_and(|b| b.tiers.iter().all(|t| bags.contains(t))))
}

pub fn short_key(key: &str, mask: usize) -> String {
    format!("{key}{MARK}{mask}")
}

pub fn message(file: &str, key: &str) -> String {
    format!("{}:{key}", file.trim_end_matches(".msbt"))
}

pub fn forks(jobs: &[Job], lines: &[Line]) -> Vec<Fork> {
    let mut out: Vec<Fork> = Vec::new();
    for j in jobs {
        if let Some(b) = j.bags {
            out.extend(j.names.iter().map(|k| Fork { file: j.file, key: k, asks: vec![b] }));
        }
    }
    out.extend(lines.iter().filter(|l| !l.asks.is_empty()).map(|l| Fork { file: l.file, key: l.key, asks: l.asks.clone() }));
    out
}

fn said(was: &Kind, fork: &Fork, mask: usize) -> Kind {
    let mut k: Kind = was.clone();
    if mask == 0 {
        return k;
    }
    let from: Val = Val::Str(message(fork.file, fork.key));
    if let Some(c) = k.params_mut() {
        for (_, v) in c.items.iter_mut().filter(|(_, v)| *v == from) {
            *v = Val::Str(message(fork.file, &short_key(fork.key, mask)));
        }
    }
    k
}

fn push(f: &mut Flow, kind: Kind) -> Res<u16> {
    let i: u16 = u16::try_from(f.events.len()).map_err(|_| E::Format("prize ammo: the flow is full"))?;
    f.events.push(Event { name: format!("{EVENT}{i}"), kind });
    Ok(i)
}

fn tree(f: &mut Flow, was: &Kind, fork: &Fork, ask: (u16, u16), depth: usize, mask: usize, leaves: &mut Vec<u16>) -> Res<Kind> {
    let Some(bags) = fork.asks.get(depth).copied() else {
        return Ok(said(was, fork, mask));
    };
    let mut ways: [u16; 2] = [0; 2];
    for (n, way) in ways.iter_mut().enumerate() {
        let k: Kind = tree(f, was, fork, ask, depth + 1, mask | (n << depth), leaves)?;
        *way = push(f, k)?;
        if depth + 1 == fork.asks.len() {
            leaves.push(*way);
        }
    }
    let mut other: u16 = ways[1];
    for (i, bag) in bags.iter().enumerate().rev() {
        let c: Cont = Cont { items: vec![("ActorName".to_string(), Val::Str((*bag).to_string()))] };
        let cases: Vec<Case> = vec![Case { val: 0, ev: ways[0] }, Case { val: 1, ev: other }];
        let k: Kind = Kind::Switch { actor: ask.0, query: ask.1, cases, params: Some(c) };
        if i == 0 {
            return Ok(k);
        }
        other = push(f, k)?;
    }
    Err(E::Format("prize ammo: ammo with no bag to ask for"))
}

pub fn patch(b: &mut Bf, forks: &[&Fork]) -> Res<()> {
    let f: &mut Flow = b.flows.first_mut().ok_or(E::Format("prize ammo: the flow file has no flow"))?;
    if f.events.iter().any(|e| e.name.starts_with(EVENT)) {
        return Err(E::Format("prize ammo: the flow is already patched"));
    }
    for fork in forks {
        let from: Val = Val::Str(message(fork.file, fork.key));
        let at: Vec<usize> = (0..f.events.len()).filter(|&i| f.events[i].kind.params().is_some_and(|c| c.items.iter().any(|(_, v)| *v == from))).collect();
        if at.is_empty() {
            return Err(E::Msg(format!("prize ammo: {} never says {}, the game files differ", f.name, message(fork.file, fork.key))));
        }
        for i in at {
            let was: Kind = f.events[i].kind.clone();
            let ask: (u16, u16) = crate::progressive::ensure_query(f)?;
            let mut leaves: Vec<u16> = Vec::new();
            f.events[i].kind = tree(f, &was, fork, ask, 0, 0, &mut leaves)?;
            if matches!(was, Kind::Sub { .. }) {
                for e in f.entries.iter_mut() {
                    if let Some(p) = e.subs.iter().position(|x| usize::from(*x) == i) {
                        e.subs.remove(p);
                        e.subs.extend(&leaves);
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn copies(raw: &[u8], forks: &[Fork]) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let files: BTreeSet<&str> = forks.iter().map(|x| x.file).collect();
    for file in files {
        let e: &sarc::Entry = sarc::get(&es, file).ok_or_else(|| E::Msg(format!("the language archive has no {file}")))?;
        let mut m: Msbt = msbt::parse(&e.data)?;
        for x in forks.iter().filter(|x| x.file == file) {
            let v: Vec<u8> = m.raw(x.key).ok_or_else(|| E::Msg(format!("{file} has no {}", x.key)))?.to_vec();
            for mask in 1..1usize << x.asks.len() {
                m.add_raw(&short_key(x.key, mask), v.clone())?;
            }
        }
        sarc::set(&mut es, file, m.write()?);
    }
    sarc::write(&es)
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &std::path::Path, d: &Data, seed: &SeedFile, any_fish: bool, reveal: bool) -> Res<()> {
    let all: Vec<Fork> = forks(&prize_text::jobs(d, seed, reveal), &prize_games::lines(d, seed, any_fish, reveal));
    crate::prize_lines::stage_flows(rf, late, work, d, seed, reveal)?;
    let flows: BTreeSet<&str> = FLOWS.iter().map(|x| x.0).collect();
    for flow in flows {
        let mine: Vec<&Fork> = all.iter().filter(|x| FLOWS.contains(&(flow, x.file))).collect();
        if !mine.is_empty() {
            crate::story_skip::stage_late(rf, late, work, flow, |b| patch(b, &mine))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow_locations::{Change, Choice, Stage};
    use crate::msbt::Tok;
    use crate::prize_games::GAMES;

    const AMMO: [&str; 3] = ["Bombs (10)", "Arrows (30)", "Deku Seeds (30)"];
    const OWNED: [&[&str]; 6] = [&[], &["Item_BombBag_Small"], &["Item_Quiver_Large"], &["Item_BulletBag_Medium"], &["Item_BombBag_Large", "Item_Quiver_Small"], &["Item_BombBag_Medium", "Item_Quiver_Medium", "Item_BulletBag_Large"]];
    const CHESTS: [(&str, u64); 3] = [("Market Treasure Chest Game Reward", crate::slice::treasure::FIRST), ("Graveyard Dampe Race Hookshot Chest", crate::special::DAMPE_HOOK), ("Gerudo Training Ground Maze Path Final Chest", crate::special::ICE_ARROWS)];

    fn romfs() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn spots() -> Vec<&'static str> {
        let mut out: Vec<&'static str> = GAMES.iter().flat_map(|g| g.slots.iter().flat_map(|s| s.at.iter().copied())).collect();
        out.extend(["LLR Talons Chickens", "Graveyard Dampe Race Hookshot Chest"]);
        let set: BTreeSet<&str> = out.into_iter().collect();
        set.into_iter().collect()
    }

    fn seed(p: &[(&str, &str)]) -> SeedFile {
        let mut s: SeedFile = SeedFile { seed: String::new(), settings_string: String::new(), game: String::new(), generator: String::new(), placements: Default::default(), shops: Default::default(), entrances: Default::default(), copies: Default::default(), named: Default::default(), tiers: Default::default(), drops: Default::default(), kits: Default::default(), cold: Default::default(), giver_test: None };
        for (a, b) in p {
            s.placements.insert(a.to_string(), b.to_string());
        }
        s
    }

    fn everywhere(turn: usize) -> SeedFile {
        let p: Vec<(&str, &str)> = spots().into_iter().enumerate().map(|(i, l)| (l, AMMO[(i + turn) % AMMO.len()])).collect();
        seed(&p)
    }

    fn has(owned: &[&str], b: Bags) -> bool {
        b.iter().any(|x| owned.contains(x))
    }

    fn walk(f: &Flow, from: usize, owned: &[&str]) -> usize {
        let mut at: usize = from;
        for _ in 0..40 {
            let Kind::Switch { actor, query, cases, params } = &f.events[at].kind else {
                return at;
            };
            let asked: Option<&Val> = params.as_ref().and_then(|c| c.get("ActorName"));
            let bag: Option<&str> = match asked {
                Some(Val::Str(s)) if s.contains("BombBag") || s.contains("Quiver") || s.contains("BulletBag") => Some(s),
                _ => None,
            };
            let (Some(bag), "EventQueryCheckIsGet") = (bag, f.actors[usize::from(*actor)].queries[usize::from(*query)].as_str()) else {
                return at;
            };
            let way: u32 = u32::from(!owned.contains(&bag));
            at = usize::from(cases.iter().find(|c| c.val == way).unwrap().ev);
        }
        panic!("{} loops from {from}", f.name);
    }

    fn word<'a>(f: &'a Flow, at: usize, key: &str) -> &'a str {
        match f.events[at].kind.params().and_then(|c| c.get(key)) {
            Some(Val::Str(s)) => s,
            _ => "",
        }
    }

    fn saying(f: &Flow, message: &str) -> Vec<usize> {
        (0..f.events.len()).filter(|&i| f.events[i].kind.params().is_some_and(|c| c.items.iter().any(|(_, v)| *v == Val::Str(message.to_string())))).collect()
    }

    fn vanilla(rf: &mut Romfs, flow: &str) -> Vec<u8> {
        rf.read_zs(&format!("Event/EventFlow/{flow}.bfevfl.zs")).unwrap()
    }

    fn locations_of(f: &Fork) -> Vec<&'static str> {
        if f.file == prize_text::TALON {
            return vec!["LLR Talons Chickens"];
        }
        if f.file == prize_text::DAMPE {
            return vec!["Graveyard Dampe Race Hookshot Chest"];
        }
        let (g, text): (&prize_games::Game, &str) = GAMES.iter().filter(|g| g.file == f.file).find_map(|g| g.lines.iter().find(|(k, _)| *k == f.key).map(|(_, t)| (g, *t))).unwrap();
        g.slots.iter().enumerate().filter(|(n, _)| text.contains(&format!("%{}", n + 1))).map(|(_, s)| s.at[0]).collect()
    }

    #[test]
    fn the_rupees_named_are_the_rupees_given() {
        let blue: i32 = 5;
        assert_eq!(crate::progressive::NO_BAG, "TBox_Rupee_Blue");
        assert_eq!(SHORT, format!("{} rupees", blue + crate::progressive::NO_BAG_EXTRA));
        assert_eq!(SHORT_SHOWN, format!("{blue} rupees"));
    }

    #[test]
    fn every_message_file_with_a_prize_line_has_a_flow() {
        let files: BTreeSet<&str> = GAMES.iter().map(|g| g.file).chain([prize_text::TALON, prize_text::DAMPE]).collect();
        assert_eq!(files, FLOWS.iter().map(|x| x.1).collect::<BTreeSet<&str>>());
    }

    #[test]
    fn ammo_at_a_prize_forks_its_lines_and_other_prizes_fork_nothing() {
        let d: Data = Data::load().unwrap();
        let s: SeedFile = everywhere(0);
        let all: Vec<Fork> = forks(&prize_text::jobs(&d, &s, true), &prize_games::lines(&d, &s, true, true));
        let keys: BTreeSet<(&str, &str)> = all.iter().map(|f| (f.file, f.key)).collect();
        assert_eq!(keys.len(), all.len());
        assert_eq!(all.len(), 62,"{keys:?}");
        for spot in spots() {
            assert!(all.iter().any(|f| locations_of(f).contains(&spot)), "{spot}");
        }
        let lens: Vec<(&str, &str)> = spots().into_iter().map(|l| (l, "Lens of Truth")).collect();
        let chus: Vec<(&str, &str)> = spots().into_iter().map(|l| (l, "Bombchus (10)")).collect();
        for p in [lens, chus] {
            let s: SeedFile = seed(&p);
            let lines: Vec<Line> = prize_games::lines(&d, &s, true, true);
            assert!(!lines.is_empty() && lines.iter().all(|l| l.asks.is_empty() && l.short.is_empty()));
            assert!(forks(&prize_text::jobs(&d, &s, true), &lines).is_empty());
        }
    }

    #[test]
    fn every_line_names_what_the_hand_over_really_gives_for_the_bags_link_has() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let mut second: usize = 0;
        let mut checked: usize = 0;
        for turn in 0..AMMO.len() {
            let s: SeedFile = everywhere(turn);
            let item = |spot: &str| -> &str { s.placements.get(spot).unwrap() };
            let cs: Vec<Choice> = spots().into_iter().filter(|l| d.flow.by_name(l).is_some()).map(|l| Choice { location: l.to_string(), item: d.item(item(l)).unwrap().actor.clone().unwrap() }).collect();
            assert_eq!(cs.len() + CHESTS.len(), spots().len());
            let opts: crate::flow_locations::Opts = crate::flow_locations::Opts { untested: true, ..Default::default() };
            let staged: Stage = crate::flow_locations::stage_merged(&mut rf, &d.flow, &cs, &[], &[], &std::collections::BTreeMap::new(), &opts).unwrap();
            let all: Vec<Fork> = forks(&prize_text::jobs(&d, &s, true), &prize_games::lines(&d, &s, true, true));
            let mut granted: BTreeSet<&str> = BTreeSet::new();
            let touched: BTreeSet<&str> = staged.changes.iter().filter(|c| spots().contains(&c.location.as_str())).map(|c| c.file.trim_end_matches(".bfevfl")).collect();
            for flow in FLOWS.iter().map(|x| x.0).chain(touched).collect::<BTreeSet<&str>>() {
                let path: String = format!("Event/EventFlow/{flow}.bfevfl.zs");
                let raw: Vec<u8> = match staged.files.iter().find(|f| f.path == path) {
                    Some(f) => rf.zs.decompress(&f.z).unwrap(),
                    None => vanilla(&mut rf, flow),
                };
                let mut was: Bf = Bf::parse(&raw).unwrap();
                if flow == "MiniGame_DampeRace" {
                    prize_text::patch_race(&mut was).unwrap();
                }
                if flow == "MiniGame_Fishing" {
                    crate::qol::fishing::patch(&mut was).unwrap();
                }
                let mine: Vec<&Fork> = all.iter().filter(|x| FLOWS.contains(&(flow, x.file))).collect();
                let mut b: Bf = was.clone();
                if !mine.is_empty() {
                    patch(&mut b, &mine).unwrap();
                    assert!(patch(&mut b, &mine).is_err());
                }
                assert_eq!(Bf::parse(&b.write().unwrap()).unwrap(), b, "{flow}");
                let f: &Flow = &b.flows[0];
                for c in staged.changes.iter().filter(|c: &&Change| format!("Event/EventFlow/{}.zs", c.file) == path) {
                    let Some(spot) = spots().into_iter().find(|l| *l == c.location) else {
                        continue;
                    };
                    let need: Option<Bags> = bags(&d, spot, item(spot));
                    assert!(need.is_some(), "{spot}");
                    for owned in OWNED {
                        let got: &str = word(f, walk(f, c.index, owned), &c.param);
                        let want: &str = if need.is_none_or(|b| has(owned, b)) { &c.new } else { crate::progressive::NO_BAG };
                        assert_eq!(got, want, "{flow} {spot} {owned:?}");
                    }
                    granted.insert(spot);
                }
                for x in &mine {
                    let base: String = message(x.file, x.key);
                    let at: Vec<usize> = saying(&was.flows[0], &base);
                    assert!(!at.is_empty(), "{flow} {base}");
                    for i in at {
                        for owned in OWNED {
                            let mut mask: usize = 0;
                            for (n, b) in x.asks.iter().enumerate() {
                                if !has(owned, b) {
                                    mask |= 1 << n;
                                }
                            }
                            for spot in locations_of(x) {
                                assert!(bags(&d, spot, item(spot)).is_none_or(|b| x.asks.contains(&b)), "{base} {spot}");
                            }
                            let want: String = if mask == 0 { base.clone() } else { message(x.file, &short_key(x.key, mask)) };
                            let end: usize = walk(f, i, owned);
                            let said: Vec<&str> = f.events[end].kind.params().unwrap().items.iter().filter_map(|(_, v)| match v {
                                Val::Str(s) if s.starts_with(x.file.trim_end_matches(".msbt")) => Some(s.as_str()),
                                _ => None,
                            }).collect();
                            assert_eq!(said, vec![want.as_str()], "{flow} {base} {owned:?}");
                            second += usize::from(mask != 0);
                            checked += 1;
                        }
                    }
                }
            }
            let flows: BTreeSet<&str> = cs.iter().map(|c| c.location.as_str()).collect();
            assert_eq!(granted.into_iter().collect::<BTreeSet<&str>>(), flows);
        }
        println!("{second} of {checked} line and bag states lack a bag and take a second version");
        assert!(second > 0 && second < checked);
    }

    #[test]
    fn a_chest_prize_asks_the_same_bags_as_its_lines() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let raw: Vec<u8> = rf.read_zs(crate::progressive::BIG_FLOW).unwrap();
        for name in AMMO {
            let actor: &str = d.item(name).unwrap().actor.as_deref().unwrap();
            let mut b: Bf = Bf::parse(&raw).unwrap();
            crate::progressive::guard(&mut b.flows[0], actor).unwrap();
            let f: &Flow = &b.flows[0];
            let entry: String = crate::progressive::entry_name(&crate::progressive::guard_family(actor));
            let main: usize = usize::from(f.entries.iter().find(|e| e.name == entry).unwrap().main);
            for (spot, _) in CHESTS {
                let s: SeedFile = seed(&[(spot, name)]);
                let all: Vec<Fork> = forks(&prize_text::jobs(&d, &s, true), &prize_games::lines(&d, &s, true, true));
                let mine: Vec<&Fork> = all.iter().filter(|x| x.key != "Talk_152" && x.file != prize_games::FISHING).collect();
                assert!(!mine.is_empty() && mine.iter().all(|x| x.asks == vec![bags(&d, spot, name).unwrap()]), "{spot} {name}");
            }
            for owned in OWNED {
                let got: &str = word(f, walk(f, main, owned), "ContentName");
                let want: &str = if has(owned, crate::progressive::bags_of(actor).unwrap()) { actor } else { crate::progressive::NO_BAG };
                assert_eq!(got, want, "{name} {owned:?}");
            }
        }
    }

    #[test]
    fn archery_keeps_the_ammo_in_the_pitch_when_the_first_prize_brings_its_bag() {
        let d: Data = Data::load().unwrap();
        let said = |first: &str, then: &str| -> Vec<Line> {
            let s: SeedFile = seed(&[("GF HBA 1000 Points", first), ("GF HBA 1500 Points", then)]);
            prize_games::lines(&d, &s, true, true).into_iter().filter(|l| l.file == prize_games::ARCHERY).collect()
        };
        let asked = |l: &[Line], key: &str| -> Vec<Bags> { l.iter().find(|x| x.key == key).unwrap().asks.clone() };
        for (first, ammo) in [("Bomb Bag", "Bombs (10)"), ("Bow", "Arrows (30)"), ("Slingshot", "Deku Seeds (30)")] {
            let l: Vec<Line> = said(first, ammo);
            let pitch: &Line = l.iter().find(|x| x.key == "Talk_16").unwrap();
            assert!(pitch.asks.is_empty() && pitch.short.is_empty(), "{first} then {ammo}: {:?}", pitch.short);
            assert!(pitch.body.contains(&crate::npc_hints::item_phrase(ammo)) && !pitch.body.contains(SHORT), "{}", pitch.body);
            let need: Bags = bags(&d, "GF HBA 1500 Points", ammo).unwrap();
            for key in ["Talk_17", "Talk_07_3"] {
                assert_eq!(asked(&l, key), vec![need], "{first} then {ammo} {key}");
            }
        }
        for (first, ammo) in [("Bomb Bag", "Arrows (30)"), ("Bow", "Bombs (10)"), ("Slingshot", "Arrows (30)"), ("Lens of Truth", "Bombs (10)"), ("Arrows (10)", "Arrows (30)")] {
            let need: Bags = bags(&d, "GF HBA 1500 Points", ammo).unwrap();
            assert_eq!(asked(&said(first, ammo), "Talk_16"), vec![need], "{first} then {ammo}");
        }
        let both: Vec<Line> = said("Bombs (10)", "Bomb Bag");
        assert_eq!(asked(&both, "Talk_16"), vec![bags(&d, "GF HBA 1000 Points", "Bombs (10)").unwrap()]);
        let two: Vec<&str> = GAMES.iter().filter(|g| g.slots.len() > 1).map(|g| g.file).collect();
        assert_eq!(two, vec![prize_games::ARCHERY]);
    }

    #[test]
    fn archery_hands_the_first_prize_over_before_the_second() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let b: Bf = Bf::parse(&vanilla(&mut rf, "Minigame_HorsebackArchery")).unwrap();
        let f: &Flow = &b.flows[0];
        let entry = |i: usize| -> &str {
            match &f.events[i].kind {
                Kind::Sub { entry, .. } => entry,
                _ => "",
            }
        };
        let before = |i: usize| -> Vec<(usize, u32)> {
            let to: u16 = u16::try_from(i).unwrap();
            (0..f.events.len())
                .flat_map(|n| match &f.events[n].kind {
                    Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => vec![(n, u32::MAX); usize::from(*next == to)],
                    Kind::Switch { cases, .. } | Kind::SubSwitch { cases, .. } => cases.iter().filter(|c| c.ev == to).map(|c| (n, c.val)).collect(),
                    Kind::Fork { forks, .. } => vec![(n, u32::MAX); usize::from(forks.contains(&to))],
                    Kind::Label { .. } => Vec::new(),
                })
                .collect()
        };
        let mut seen: usize = 0;
        for i in 0..f.events.len() {
            let from: Vec<(usize, u32)> = before(i);
            match entry(i) {
                "HourseBackArchery_MakeQuiverLarger_DoubleGet" => {
                    assert!(!from.is_empty() && from.iter().all(|(n, _)| entry(*n) == "HourseBackArchery_HeartGet"), "{i} {from:?}");
                }
                "HourseBackArchery_MakeQuiverLarger" => {
                    let won: Val = Val::Str("MiniGame_HorsebackArchery_GotaHeart".to_string());
                    assert!(!from.is_empty() && from.iter().all(|(n, v)| *v == 0 && f.events[*n].kind.params().and_then(|c| c.get("GameDataName")) == Some(&won)), "{i} {from:?}");
                }
                _ => continue,
            }
            assert!(f.entries.iter().all(|e| usize::from(e.main) != i), "{i}");
            seen += 1;
        }
        assert_eq!(seen, 2);
    }

    #[test]
    fn a_build_calls_the_ammo_stage_and_the_pond_text() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        let d: Data = Data::load().unwrap();
        let mut st: crate::settings::Settings = crate::settings::Settings::default();
        st.set(prize_text::SETTING, crate::settings::Value::Bool(true)).unwrap();
        st.set(prize_text::REVEAL, crate::settings::Value::Bool(true)).unwrap();
        let mut g: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &st, "prize stages", &crate::slice::GenOpts::default()).unwrap();
        let spot: &str = "LLR Talons Chickens";
        let at: String = g.seed_file.placements.iter().find(|(l, i)| d.cat.by_name(l).is_some_and(|c| c.kind == "chest") && bags(&d, spot, i).is_some()).map(|(l, _)| l.clone()).unwrap();
        let ammo: String = g.seed_file.placements[&at].clone();
        let there: String = g.seed_file.placements.insert(spot.to_string(), ammo).unwrap();
        g.seed_file.placements.insert(at, there);
        let load: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_prize_stages_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&load);
        let out: std::path::PathBuf = crate::slice::edit::build(&g.seed_file, &root, &load, "prize stages").unwrap().root.join("romfs");
        let mut missing: Vec<String> = Vec::new();
        let flow: std::path::PathBuf = out.join("Event").join("EventFlow").join("Minigame_FindOutCucco.bfevfl.zs");
        let b: Bf = Bf::parse(&rf.zs.decompress(&std::fs::read(flow).unwrap()).unwrap()).unwrap();
        for key in ["Talk_09_2", "Talk_29", "Talk_30"] {
            let short: String = message(prize_text::TALON, &short_key(key, 1));
            if saying(&b.flows[0], &short).is_empty() || !b.flows[0].events.iter().any(|e| e.name.starts_with(EVENT)) {
                missing.push(format!("bag question before {key}"));
            }
        }
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| crate::dungeon_text::is_english(l)) {
            let file: std::path::PathBuf = l.split('/').fold(out.clone(), |a, s| a.join(s));
            let raw: Vec<u8> = rf.zs.decompress(&std::fs::read(file).unwrap()).unwrap();
            if !markup(&raw, prize_text::TALON, &short_key("Talk_29", 1)).is_some_and(|t| plain(&t).contains(SHORT)) {
                missing.push(format!("{l} second Talk_29"));
            }
            for (key, want) in [("Talk_145", "you caught a fish"), ("Talk_152", "any fish"), ("Talk_153", "any fish")] {
                if !markup(&raw, prize_games::FISHING, key).is_some_and(|t| plain(&t).contains(want)) {
                    missing.push(format!("{l} pond {key}"));
                }
            }
        }
        let _ = std::fs::remove_dir_all(&load);
        assert!(missing.is_empty(), "{missing:#?}");
    }

    fn markup(raw: &[u8], file: &str, key: &str) -> Option<String> {
        let es: Vec<sarc::Entry> = sarc::parse(raw).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&es, file).unwrap().data).unwrap();
        let t: Vec<Tok> = m.text(key).ok()?;
        Some(msbt::to_markup(&t))
    }

    fn plain(t: &str) -> String {
        let mut out: String = String::new();
        let mut code: bool = false;
        for c in t.replace(crate::npc_hints::PAGE, " ").replace('\n', " ").chars() {
            match c {
                '{' => code = true,
                '}' => code = false,
                _ if !code => out.push(c),
                _ => {}
            }
        }
        out.split_whitespace().collect::<Vec<&str>>().join(" ").to_lowercase()
    }

    #[test]
    fn every_language_has_the_new_lines_and_only_english_rewords_them() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let langs: Vec<String> = crate::hints::languages(&rf).unwrap();
        let mut others: usize = 0;
        for turn in 0..AMMO.len() {
            let s: SeedFile = everywhere(turn);
            let all: Vec<Fork> = forks(&prize_text::jobs(&d, &s, true), &prize_games::lines(&d, &s, true, true));
            let mut more: Vec<Out> = Vec::new();
            prize_text::stage_text(&mut rf, &d, false, true, true, &s, &mut more).unwrap();
            assert!(more.is_empty());
            prize_text::stage_text(&mut rf, &d, true, true, true, &s, &mut more).unwrap();
            assert_eq!(more.len(), langs.len());
            for l in &langs {
                let was: Vec<u8> = rf.read_zs(l).unwrap();
                let z: &Out = more.iter().find(|o| o.path == *l).unwrap();
                let out: Vec<u8> = rf.zs.decompress(&z.z).unwrap();
                for x in &all {
                    for mask in 1..1usize << x.asks.len() {
                        let key: String = short_key(x.key, mask);
                        assert!(markup(&was, x.file, &key).is_none());
                        let new: String = markup(&out, x.file, &key).unwrap();
                        if !crate::dungeon_text::is_english(l) {
                            assert_eq!(Some(new), markup(&was, x.file, x.key), "{l} {key}");
                            assert_eq!(markup(&out, x.file, x.key), markup(&was, x.file, x.key), "{l} {key}");
                            others += 1;
                            continue;
                        }
                        let low: String = plain(&new);
                        let base: String = plain(&markup(&out, x.file, x.key).unwrap());
                        let gone: Vec<&str> = locations_of(x).into_iter().filter(|spot| x.asks.iter().position(|a| bags(&d, spot, &s.placements[*spot]) == Some(*a)).is_some_and(|n| mask >> n & 1 == 1)).collect();
                        assert!(!gone.is_empty(), "{l} {key}");
                        let said: usize = gone.iter().map(|spot| short(spot)).collect::<BTreeSet<&str>>().into_iter().map(|w| low.matches(w).count()).sum();
                        assert_eq!(said, gone.len(), "{l} {key} {low}");
                        for spot in &gone {
                            let lost: String = crate::npc_hints::item_phrase(&s.placements[*spot]).to_lowercase();
                            assert!(base.contains(&lost) && !low.contains(&lost), "{l} {key} {low}");
                        }
                        assert!(new.split(crate::npc_hints::PAGE).all(|p| p.split('\n').count() <= crate::npc_hints::LINES && p.split('\n').all(|n| crate::npc_hints::visible(n) <= crate::npc_hints::WIDTH)), "{l} {key} {new}");
                        println!("SHORT {} {key}: {}", x.file, new.replace('\n', " / "));
                    }
                }
            }
        }
        assert!(others > 0);
    }
}
