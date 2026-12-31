use std::collections::BTreeSet as BS;

use crate::error::Res;
use crate::progression_places::{Opts, TOKEN};
use crate::settings::seed::SeedFile;
use crate::settings::{Settings, Value};
use crate::slice::data::{Data, Item};
use crate::spoiler::{pivotal, playthrough, Spoiler};
use crate::world::{LocId, Placement, World};

pub const FILLER: [&str; 20] = [
    "Rupees (5)",
    "Rupee (1)",
    "Rupees (20)",
    "Bomb (1)",
    "Bombs (5)",
    "Bombs (10)",
    "Bombs (20)",
    "Arrows (5)",
    "Arrows (10)",
    "Arrows (30)",
    "Deku Nuts (5)",
    "Deku Nuts (10)",
    "Deku Stick (1)",
    "Deku Sticks (3)",
    "Deku Seeds (30)",
    "Recovery Heart",
    "Magic Jar (Large)",
    "Rupees (50)",
    "Rupees (200)",
    "Business Scrub Seed",
];
pub const LOW: [&str; 3] = [FILLER[0], FILLER[1], FILLER[2]];
pub const SPARE: [&str; 3] = [FILLER[17], FILLER[18], FILLER[19]];
pub const BLANK: &str = FILLER[1];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeySet {
    pub route: BS<String>,
    pub hero: BS<String>,
}

impl KeySet {
    pub fn is_required(&self, loc: &str) -> bool {
        self.route.contains(loc)
    }

    pub fn is_hero(&self, loc: &str) -> bool {
        self.hero.contains(loc)
    }

    pub fn of(w: &World, place: &Placement, sp: &Spoiler) -> KeySet {
        let names = |v: &[LocId]| -> BS<String> { v.iter().map(|l| w.locs[*l].name.clone()).collect() };
        KeySet { route: names(&sp.required), hero: names(&pivotal(w, place, &sp.required)) }
    }
}

pub fn compute(w: &World, place: &Placement) -> Option<KeySet> {
    let sp: Spoiler = playthrough(w, place).ok()?;
    Some(KeySet::of(w, place, &sp))
}

pub fn of_seed(d: &Data, seed: &SeedFile) -> KeySet {
    if let Some(k) = &seed.key_items {
        return k.clone();
    }
    let seed: SeedFile = crate::key_rings::whole(&crate::frost::plain(seed));
    solo(d, &seed).unwrap_or_else(|| candidates(d, &seed))
}

pub fn solo(d: &Data, seed: &SeedFile) -> Option<KeySet> {
    if seed.placements.values().any(|i| i.starts_with(crate::ap::item::LABEL)) {
        return None;
    }
    let (w, place): (World, Placement) = crate::slice::starts::rebuild(d, &judged(seed).ok()?).ok()?;
    compute(&w, &place)
}

fn judged(seed: &SeedFile) -> Res<SeedFile> {
    let mut out: SeedFile = seed.clone();
    let mut s: Settings = seed.settings()?.settings;
    if s.text(crate::slice::no_logic::SETTING)? == crate::slice::no_logic::ON {
        s.set(crate::slice::no_logic::SETTING, Value::s(crate::slice::no_logic::OFF))?;
        out.settings_string = s.encode()?;
    }
    Ok(out)
}

pub fn candidates(d: &Data, seed: &SeedFile) -> KeySet {
    let o: Opts = seed.settings().map(|l| crate::progression_places::read(&l.settings, &mut Vec::new())).unwrap_or_default();
    let route: BS<String> = seed.placements.iter().filter(|(_, i)| candidate(d, &o, i)).map(|(l, _)| l.clone()).collect();
    KeySet { route, hero: BS::new() }
}

pub fn candidate(d: &Data, o: &Opts, item: &str) -> bool {
    d.item(item).is_some_and(|i| counts(i, o.hearts, o.tokens))
}

pub fn counts(i: &Item, hearts: bool, tokens: bool) -> bool {
    let heart: bool = crate::slice::generate::HEARTS.iter().any(|h| i.name.starts_with(h));
    i.adv && (hearts || !heart) && (tokens || i.name != TOKEN)
}

pub fn filler(d: &Data, item: &str) -> bool {
    FILLER.contains(&item) || d.item(item).is_some_and(|i| !i.adv && i.kind == "Shop" && item != "Sold Out")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap as BM;

    use super::*;
    use crate::chest_size::Want;
    use crate::enemy_insanity::credit::Item as Drop;
    use crate::hints::mix::Areas;
    use crate::hints::Hint;
    use crate::loot_hints::{HintMode, Hints};
    use crate::progression_places::{item_kind, KEY};
    use crate::slice::generate::{generate_data, GenOpts, Generated};

    const ENEMIES: &str = "shuffle_enemy_items";

    fn made(d: &Data, name: &str, set: &[(&str, Value)]) -> Generated {
        let mut s: Settings = Settings::default();
        for (k, v) in set {
            s.set(k, v.clone()).unwrap();
        }
        generate_data(d, &s.finish().unwrap(), name, &GenOpts { spoiler: true, ..GenOpts::default() }).unwrap()
    }

    fn plans() -> Vec<(&'static str, Vec<(&'static str, Value)>)> {
        let chests: (&str, Value) = ("shuffle_chests", Value::s("all"));
        let pots: (&str, Value) = ("shuffle_pots", Value::s("all"));
        let foes: (&str, Value) = (ENEMIES, Value::s("all"));
        let souls: (&str, Value) = (crate::enemy_souls::SETTING, Value::Bool(true));
        vec![
            ("standard", vec![chests.clone()]),
            ("enemies", vec![chests.clone(), foes.clone()]),
            ("souls", vec![chests.clone(), souls.clone()]),
            ("everything", vec![chests, pots, foes, souls]),
        ]
    }

    fn helpful(keys: &KeySet) -> Hints<'_> {
        Hints { mode: HintMode::Helpful, keys, seed: "" }
    }

    fn chests(d: &Data, seed: &SeedFile, keys: &KeySet, bad: &mut Vec<String>) -> usize {
        let sizes: BM<u64, Want> = crate::chest_size::wanted(d, seed, &helpful(keys), true);
        let small: BS<u64> = crate::chest_size::small_hearts(d, seed, &helpful(keys), true);
        let mut n: usize = 0;
        for loc in seed.placements.keys() {
            let Some(l) = d.cat.by_name(loc) else {
                continue;
            };
            for r in &l.refs {
                let big: Option<bool> = if l.kind == "bossheart" { Some(!small.contains(&r.hash)) } else { sizes.get(&r.hash).map(|w| w.big) };
                if let Some(big) = big {
                    n += 1;
                    if big != keys.route.contains(loc) {
                        bad.push(format!("chest {loc} big {big}"));
                    }
                }
            }
        }
        n
    }

    fn enemies(d: &Data, seed: &SeedFile, keys: &KeySet, bad: &mut Vec<String>) -> usize {
        let tiers: BM<String, String> = crate::slice::tier_order::fixed_actors(d, seed).unwrap().assign;
        let v: Vec<Drop> = crate::enemy_insanity::credit::items(d, seed, &tiers, &helpful(keys)).unwrap();
        for i in v.iter().filter(|i| i.junk == keys.route.contains(&i.loc)) {
            bad.push(format!("enemy {} junk {}", i.loc, i.junk));
        }
        v.len()
    }

    fn hints(d: &Data, seed: &SeedFile, keys: &KeySet, bad: &mut Vec<String>) -> usize {
        let at: BS<(String, String)> = seed
            .placements
            .iter()
            .filter(|(l, _)| keys.route.contains(*l))
            .filter_map(|(l, i)| Some((crate::hints::item_text(i), crate::npc_hints::place(d, seed, l)?)))
            .collect();
        let told: Vec<Hint> = crate::hints::candidates(d, seed, keys).into_iter().chain(crate::hints::mix::regular_candidates(d, seed, keys)).collect();
        for h in told.iter().filter(|h| !at.contains(&(h.item.clone(), h.place.clone()))) {
            bad.push(format!("hint {h:?}"));
        }
        let areas: Areas = crate::hints::mix::areas(d, seed, keys);
        assert!(!areas.hero.is_empty());
        for l in &keys.route {
            if crate::npc_hints::place(d, seed, l).is_some_and(|a| areas.fool.contains(&a)) {
                bad.push(format!("foolish area holds {l}"));
            }
        }
        told.len()
    }

    #[test]
    fn feat_key_items_parity_across_all_consumers() {
        let d: Data = Data::load().unwrap();
        for (name, set) in plans() {
            let g: Generated = made(&d, &format!("key items {name}"), &set);
            let seed: SeedFile = SeedFile::parse(&g.seed_file.to_text()).unwrap();
            let keys: KeySet = of_seed(&d, &seed);
            assert_eq!(keys, g.keys, "{name}: the seed file keeps the set");
            assert_eq!(of_seed(&d, &SeedFile { key_items: None, ..seed.clone() }), g.keys, "{name}: a seed file without the set gives the same one");
            let mut bad: Vec<String> = Vec::new();
            for loc in seed.placements.keys() {
                if (item_kind(&g.places, loc) == KEY) != keys.route.contains(loc) {
                    bad.push(format!("spoiler {loc}"));
                }
            }
            let n: [usize; 3] = [chests(&d, &seed, &keys, &mut bad), enemies(&d, &seed, &keys, &mut bad), hints(&d, &seed, &keys, &mut bad)];
            println!("{name}: {} placements, {} required, {} hero, {} chests, {} enemy items, {} hints, {} mismatches", seed.placements.len(), keys.route.len(), keys.hero.len(), n[0], n[1], n[2], bad.len());
            assert_eq!(bad, Vec::<String>::new(), "{name}");
            assert!(n[0] > 0 && n[2] > 0 && (n[1] > 0) == set.iter().any(|x| x.0 == ENEMIES), "{name}: {n:?}");
            for (loc, item) in seed.placements.iter().filter(|(l, _)| keys.route.contains(*l)) {
                assert!(candidate(&d, &g.places, item), "{name}: {loc} is required and holds {item}");
            }
            assert!(keys.hero.is_subset(&keys.route), "{name}");
        }
    }

    #[test]
    fn a_seed_file_without_the_set_still_loads_and_the_set_leaves_the_checksum_alone() {
        let old: SeedFile = SeedFile::new("old", &Settings::default(), "g", BM::new()).unwrap();
        assert!(!old.to_text().contains("key_items"));
        assert_eq!(SeedFile::parse(&old.to_text()).unwrap().key_items, None);
        let keys: KeySet = KeySet { route: ["A".to_string(), "B".to_string()].into(), hero: ["A".to_string()].into() };
        let new: SeedFile = SeedFile { key_items: Some(keys.clone()), ..old.clone() };
        assert_eq!(new.checksum(), old.checksum());
        assert_eq!(SeedFile::parse(&new.to_text()).unwrap().key_items, Some(keys));
        assert!(SeedFile::parse(&new.to_text().replace("\"route\"", "\"rout\"")).is_err());
    }

    #[test]
    fn no_filler_item_is_ever_a_candidate() {
        let d: Data = Data::load().unwrap();
        for f in FILLER {
            assert!(d.item(f).is_some(), "{f}");
        }
        for (f, _) in crate::slice::place_rules::LOW_JUNK {
            assert!(filler(&d, f), "{f}");
        }
        for i in &d.items {
            assert!(!(filler(&d, &i.name) && counts(i, true, true)), "{}", i.name);
        }
    }

    #[test]
    fn a_no_logic_seed_is_judged_by_the_glitchless_rules_and_another_worlds_items_leave_only_candidates() {
        let d: Data = Data::load().unwrap();
        let hook: &str = "Progressive Hookshot";
        let put: BM<String, String> = [("KF Midos Top Left Chest", hook), ("KF Midos Top Right Chest", "Rupees (5)"), ("KF Midos Bottom Left Chest", "AP: 1")].into_iter().map(|(l, i)| (l.to_string(), i.to_string())).collect();
        let seed: SeedFile = SeedFile::new("away", &Settings::default(), &d.scan.game, put).unwrap();
        assert_eq!(solo(&d, &seed), None);
        let keys: KeySet = of_seed(&d, &seed);
        assert_eq!((keys.route.into_iter().collect::<Vec<String>>(), keys.hero.len()), (vec!["KF Midos Top Left Chest".to_string()], 0));
        let g: Generated = made(&d, "no logic", &[("shuffle_chests", Value::s("all")), (crate::slice::no_logic::SETTING, Value::s(crate::slice::no_logic::ON))]);
        assert_eq!(g.keys, of_seed(&d, &SeedFile { key_items: None, ..g.seed_file.clone() }));
        assert!(!g.keys.route.is_empty());
    }
}
