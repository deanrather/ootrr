use crate::prize_games::{self, Line, Named, FISHING};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;

pub struct Swap {
    pub key: &'static str,
    pub from: &'static str,
    pub to: &'static str,
}

const fn swap(key: &'static str, from: &'static str, to: &'static str) -> Swap {
    Swap { key, from, to }
}

pub const SWAPS: [Swap; 7] = [
    swap("Talk_01", "a big enough", "any"),
    swap("Talk_01_2", "a big enough", "any"),
    swap("Talk_51", "a big enough", "any"),
    swap("Talk_129", "a big enough", "any"),
    swap("Talk_129_2", "a big enough", "any"),
    swap("Talk_144", "It's seriously huge!", "That's a fine catch!"),
    swap("Talk_145", "a BIG fish", "a fish"),
];

const WHEN_DONE: &str = "Come see me when you're done fishing.{5.0} Big or small, any fish wins a {0.3:0000}prize{0.3:ffff}!";
const PITCH: &str = "Bring me {0.3:0000}any fish{0.3:ffff}, big or small, and I'll give ya %1!";
const HEART: &str = "a lovely {0.3:0000}heart-shaped{0.3:ffff} prize";
const GOLD: &str = "a shiny {0.3:0000}golden{0.3:ffff} prize";

fn pitch(d: &Data, seed: &SeedFile, key: &'static str, at: &str, keep: Option<&str>, usual: &str, reveal: bool) -> Line {
    if !reveal {
        return prize_games::line(FISHING, key, PITCH, &[prize_games::mystery()]);
    }
    let named: Named = match seed.placements.get(at).filter(|i| Some(i.as_str()) != keep) {
        Some(item) => prize_games::named(d, at, item),
        None => Named { phrase: usual.to_string(), bags: None, short: crate::prize_ammo::SHORT },
    };
    prize_games::line(FISHING, key, PITCH, &[named])
}

pub fn lines(d: &Data, seed: &SeedFile, reveal: bool) -> Vec<Line> {
    vec![
        prize_games::line(FISHING, "Talk_152", WHEN_DONE, &[]),
        pitch(d, seed, "Talk_153", prize_games::FISH_CHILD[0], Some("Piece of Heart"), HEART, reveal),
        pitch(d, seed, "Talk_154", prize_games::FISH_ADULT[0], None, GOLD, reveal),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bfevfl::{Bf, Flow, Kind, Val};
    use crate::msbt::{self, Msbt};
    use crate::romfs::Romfs;
    use crate::sarc;
    use std::collections::BTreeSet;

    const STALE: [&str; 6] = ["big enough", "bigger than 50", "bigger than 60", "the bigger the fish", "caught a big fish", "seriously huge"];

    fn romfs() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Romfs::open(&p).ok()
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn seed(p: &[(&str, &str)]) -> SeedFile {
        let mut s: SeedFile = SeedFile { seed: String::new(), settings_string: String::new(), game: String::new(), generator: String::new(), placements: Default::default(), shops: Default::default(), entrances: Default::default(), copies: Default::default(), named: Default::default(), tiers: Default::default(), drops: Default::default(), kits: Default::default(), cold: Default::default(), giver_test: None };
        for (a, b) in p {
            s.placements.insert(a.to_string(), b.to_string());
        }
        s
    }

    fn markup(raw: &[u8], key: &str) -> String {
        let es: Vec<sarc::Entry> = sarc::parse(raw).unwrap();
        let m: Msbt = msbt::parse(&sarc::get(&es, FISHING).unwrap().data).unwrap();
        msbt::to_markup(&m.text(key).unwrap())
    }

    fn plain(t: &str) -> String {
        let mut out: String = String::new();
        let mut code: bool = false;
        for c in t.replace(crate::npc_hints::PAGE, " ").chars() {
            match c {
                '{' => code = true,
                '}' => code = false,
                _ if !code => out.push(c),
                _ => {}
            }
        }
        out.split_whitespace().collect::<Vec<&str>>().join(" ").to_lowercase()
    }

    fn reachable(f: &Flow) -> BTreeSet<String> {
        let mut todo: Vec<u16> = f.entries.iter().map(|e| e.main).collect();
        let mut seen: BTreeSet<u16> = BTreeSet::new();
        let mut said: BTreeSet<String> = BTreeSet::new();
        while let Some(i) = todo.pop() {
            let Some(e) = f.events.get(usize::from(i)) else {
                continue;
            };
            if !seen.insert(i) {
                continue;
            }
            for (_, v) in e.kind.params().map(|c| c.items.as_slice()).unwrap_or(&[]) {
                if let Val::Str(s) = v
                    && let Some(key) = s.strip_prefix("EventFlowMsg/MiniGame_Fishing:")
                {
                    said.insert(key.to_string());
                }
            }
            match &e.kind {
                Kind::Action { next, .. } | Kind::Join { next } | Kind::Sub { next, .. } => todo.push(*next),
                Kind::Switch { cases, params, .. } => {
                    let word = |k: &str| params.as_ref().and_then(|c| c.get(k)).cloned();
                    let any: bool = word("GameDataName") == Some(Val::Str(crate::qol::fishing::SIZE.to_string())) && word("Value") == Some(Val::Int(0));
                    todo.extend(cases.iter().filter(|c| !(any && c.val == 0)).map(|c| c.ev));
                }
                Kind::SubSwitch { cases, .. } => todo.extend(cases.iter().map(|c| c.ev)),
                Kind::Fork { join, forks } => {
                    todo.push(*join);
                    todo.extend(forks);
                }
                Kind::Label { .. } => {}
            }
        }
        said
    }

    fn stale(raw: &[u8], keys: &BTreeSet<String>) -> Vec<String> {
        keys.iter().filter(|k| STALE.iter().any(|w| plain(&markup(raw, k)).contains(w))).cloned().collect()
    }

    #[test]
    fn with_any_fish_no_line_the_pond_can_say_asks_for_a_big_one() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let mut b: Bf = Bf::parse(&rf.read_zs("Event/EventFlow/MiniGame_Fishing.bfevfl.zs").unwrap()).unwrap();
        crate::qol::fishing::patch(&mut b).unwrap();
        let keys: BTreeSet<String> = reachable(&b.flows[0]);
        let mut seen: usize = 0;
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| crate::dungeon_text::is_english(l)) {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let before: Vec<String> = stale(&raw, &keys);
            println!("without the change {} reachable fishing lines ask for size: {before:?}", before.len());
            assert_eq!(before, vec!["Talk_01", "Talk_01_2", "Talk_129", "Talk_129_2", "Talk_144", "Talk_145", "Talk_152", "Talk_153", "Talk_154", "Talk_51"]);
            for at in [vec![], vec![("LH Child Fishing", "Piece of Heart")], vec![("LH Child Fishing", "Lens of Truth"), ("LH Adult Fishing", "Bombs (10)")]] {
                let s: SeedFile = seed(&at);
                let out: Vec<u8> = crate::prize_text::text_file(&raw, &[], &prize_games::lines(&d, &s, true, true), &SWAPS).unwrap();
                assert_eq!(stale(&out, &keys), Vec::<String>::new(), "{l}");
                let es: Vec<sarc::Entry> = sarc::parse(&raw).unwrap();
                let m: Msbt = msbt::parse(&sarc::get(&es, FISHING).unwrap().data).unwrap();
                for (key, _) in m.names() {
                    let new: String = markup(&out, key);
                    if !before.iter().any(|k| k == key) {
                        assert_eq!(new, markup(&raw, key), "{l} {key}");
                        continue;
                    }
                    println!("FISH {key}: {}", new.replace('\n', " / "));
                    assert!(new.split(crate::npc_hints::PAGE).all(|p| p.split('\n').count() <= crate::npc_hints::LINES), "{l} {key} {new}");
                    if !matches!(key, "Talk_144" | "Talk_145") {
                        assert!(plain(&new).contains("any fish"), "{l} {key} {new}");
                    }
                    if ["Talk_01", "Talk_129"].contains(&key) {
                        assert!(plain(&new).contains("10 rupees"), "{l} {key}");
                    }
                    if ["Talk_01_2", "Talk_129_2", "Talk_51"].contains(&key) {
                        assert!(plain(&new).contains("30 rupees"), "{l} {key}");
                    }
                    if matches!(key, "Talk_152" | "Talk_153" | "Talk_154") {
                        assert!(new.split(crate::npc_hints::PAGE).all(|p| p.split('\n').all(|n| crate::npc_hints::visible(n) <= crate::npc_hints::WIDTH)), "{l} {key} {new}");
                    }
                }
                let child: &str = at.iter().find(|a| a.0 == "LH Child Fishing" && a.1 != "Piece of Heart").map_or("heart-shaped prize", |_| "lens of truth");
                assert!(plain(&markup(&out, "Talk_153")).contains(child), "{l} {}", markup(&out, "Talk_153"));
                let adult: &str = if at.len() == 2 { "10 bombs" } else { "golden prize" };
                assert!(plain(&markup(&out, "Talk_154")).contains(adult), "{l} {}", markup(&out, "Talk_154"));
            }
            seen += 1;
        }
        assert!(seen > 0);
    }

    #[test]
    fn without_any_fish_the_pond_keeps_its_size_condition() {
        let d: Data = Data::load().unwrap();
        let s: SeedFile = seed(&[("LH Child Fishing", "Lens of Truth"), ("LH Adult Fishing", "Boomerang")]);
        let said: Vec<Line> = prize_games::lines(&d, &s, false, true);
        assert_eq!(said.iter().map(|l| l.key).collect::<Vec<&str>>(), vec!["Talk_153", "Talk_154"]);
        assert!(said[0].body.contains("50 cm") && said[1].body.contains("60 cm"));
        assert!(prize_games::lines(&d, &seed(&[("LH Child Fishing", "Piece of Heart")]), false, true).is_empty());
        let Some(mut rf) = romfs() else {
            return;
        };
        for l in crate::hints::languages(&rf).unwrap().into_iter().filter(|l| crate::dungeon_text::is_english(l)) {
            let raw: Vec<u8> = rf.read_zs(&l).unwrap();
            let out: Vec<u8> = crate::prize_text::text_file(&raw, &[], &said, &[]).unwrap();
            for w in SWAPS {
                assert_eq!(markup(&out, w.key), markup(&raw, w.key), "{l} {}", w.key);
            }
            assert_eq!(markup(&out, "Talk_152"), markup(&raw, "Talk_152"), "{l}");
        }
    }
}
