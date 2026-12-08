use std::collections::BTreeMap as Tree;

use crate::difficulty::enemy_data::{self as ed, Dies, Kind};
use crate::error::{Error as E, Res};
use crate::json::Json;

pub const PREFIX: &str = "can_kill_";
pub const SHIELD: &str = "((is_child and Deku_Shield) or Hylian_Shield or (is_adult and Mirror_Shield))";

type Pick = fn(&Dies) -> Option<bool>;

pub const WEAPONS: &[(&str, Pick, &str)] = &[
    ("sword", |d: &Dies| d.sword, "has_sword"),
    ("bomb", |d: &Dies| d.bomb, "Bombs"),
    ("boomerang", |d: &Dies| d.boomerang, "can_use(Boomerang)"),
    ("stick", |d: &Dies| d.stick, "can_use(Sticks)"),
    ("slingshot", |d: &Dies| d.slingshot, "can_use(Slingshot)"),
    ("hammer", |d: &Dies| d.hammer, "can_use(Megaton_Hammer)"),
    ("dins_fire", |d: &Dies| d.dins_fire, "can_use(Dins_Fire)"),
    ("hookshot", |d: &Dies| d.hookshot, "can_use(Hookshot)"),
    ("shield", |d: &Dies| d.shield, SHIELD),
    ("bow", |d: &Dies| d.bow, "can_use(Bow)"),
];

pub fn families(d: &ed::Data) -> Res<Tree<String, Vec<&Kind>>> {
    let mut out: Tree<String, Vec<&Kind>> = Tree::new();
    for k in d.kinds.values() {
        let Some(f) = k.can_kill.as_ref() else {
            continue;
        };
        if !f.starts_with(PREFIX) {
            return Err(E::Msg(format!("kill helpers: {}: can_kill {f} does not start with {PREFIX}", k.id)));
        }
        out.entry(f.clone()).or_default().push(k);
    }
    Ok(out)
}

pub fn rule(family: &str, kinds: &[&Kind]) -> Res<String> {
    let soul: Option<&String> = kinds.first().and_then(|k| k.soul.as_ref());
    if let Some(k) = kinds.iter().find(|k| k.soul.as_ref() != soul) {
        return Err(E::Msg(format!("kill helpers: {family}: {} has soul {:?}, the family has {soul:?}", k.id, k.soul)));
    }
    let mut ways: Vec<String> = WEAPONS.iter().filter(|w| kinds.iter().all(|k| w.1(&k.dies_by) == Some(true))).map(|w| w.2.to_string()).collect();
    ways.extend(pair_terms(kinds));
    if ways.is_empty() {
        return Ok("False".to_string());
    }
    let any: String = ways.join(" or ");
    Ok(match soul {
        Some(s) => format!("has_soul({s}) and ({any})"),
        None => any,
    })
}

fn index(w: &str) -> Option<usize> {
    WEAPONS.iter().position(|x| x.0 == w)
}

fn alone(k: &Kind, i: usize) -> bool {
    WEAPONS[i].1(&k.dies_by) == Some(true)
}

fn takes(k: &Kind, p: [usize; 2]) -> bool {
    alone(k, p[0]) || alone(k, p[1]) || k.dies_by_combo.iter().any(|c| [index(c[0]), index(c[1])] == [Some(p[0]), Some(p[1])] || [index(c[0]), index(c[1])] == [Some(p[1]), Some(p[0])])
}

pub fn pairs(kinds: &[&Kind]) -> Vec<[usize; 2]> {
    let mut out: Vec<[usize; 2]> = Vec::new();
    for k in kinds {
        for c in &k.dies_by_combo {
            let (Some(a), Some(b)) = (index(c[0]), index(c[1])) else {
                continue;
            };
            let p: [usize; 2] = [a.min(b), a.max(b)];
            let single: bool = p.iter().any(|i| kinds.iter().all(|x| alone(x, *i)));
            if !single && kinds.iter().all(|x| takes(x, p)) && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

pub fn pair_terms(kinds: &[&Kind]) -> Vec<String> {
    pairs(kinds).iter().map(|p| format!("({} and {})", WEAPONS[p[0]].2, WEAPONS[p[1]].2)).collect()
}

pub const KEY: &str = "enemy_kill_rules";
pub const ON: &str = "on";
pub const SWORD: &str = "adult_sword or child_only(Kokiri_Sword)";
pub const GROTTOS: [(&str, &str); 2] = [("KF Storms Grotto Chest", "has_shield"), ("GV Octorok Grotto Chest", "can_use(Iron_Boots)")];

pub fn wanted(over: &[(&str, &str)]) -> bool {
    over.iter().any(|(k, v)| *k == KEY && *v == ON)
}

pub fn helpers() -> Res<String> {
    let mut j: Json = Json::obj();
    for (f, ks) in families(ed::data()?)? {
        j.put(&f, Json::from(rule(&f, &ks)?.as_str()));
    }
    j.put("has_sword", Json::from(SWORD));
    Ok(j.pretty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic_items::ItemId;
    use crate::rules::{eval, Age, Ctx};
    use crate::slice::data::Data;
    use crate::world::{Spec, World};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Dir {
        Narrower,
        Broader,
        Both,
    }

    const OLD_TEXT: &str = r#"{
    "can_kill_armos": "has_soul(Armos) and (Bombs or can_use(Megaton_Hammer))",
    "can_kill_octorok": "has_soul(Octorok) and ((is_child and (Boomerang or Slingshot or Deku_Shield or Kokiri_Sword)) or (is_adult and (Bow or Hookshot or Hylian_Shield or can_use(Slingshot) or can_use(Boomerang))))",
    "can_kill_octorok_with_bombs": "has_soul(Octorok) and (Bombs or (is_child and (Boomerang or Slingshot or Deku_Shield or Kokiri_Sword)) or (is_adult and (Bow or Hookshot or Hylian_Shield or can_use(Slingshot) or can_use(Boomerang))))",
    "can_kill_octorok_with_bombs_or_magic": "has_soul(Octorok) and (Bombs or (is_child and (Boomerang or Slingshot or Deku_Shield or Kokiri_Sword)) or (is_adult and (Magic_Meter or Bow or Hookshot or Hylian_Shield or can_use(Slingshot) or can_use(Boomerang))))",
    "can_kill_octorok_with_explosives_or_magic": "has_soul(Octorok) and (Bombs or (is_child and (Boomerang or Slingshot or Deku_Shield or Kokiri_Sword)) or (is_adult and (Magic_Meter or Bow or Hookshot or Hylian_Shield or can_use(Slingshot) or can_use(Boomerang))))",
    "can_kill_beamos": "has_soul(Beamos) and Bombs",
    "can_kill_beamos_with_bomb_flower": "has_soul(Beamos) and (Bombs or Progressive_Strength_Upgrade)",
    "can_kill_biri": "has_soul(Biri_and_Bari) and ((is_child and ((Kokiri_Sword and (can_take_damage or Nuts or Magic_Meter)) or Sticks or Boomerang or can_use(Megaton_Hammer))) or (is_adult and (can_take_damage or Nuts or Hookshot or Bow or Megaton_Hammer or Magic_Meter or can_use(Sticks))) or Bombs or (Nuts and has_bombchus) or can_use(Dins_Fire))",
    "can_kill_bari": "has_soul(Biri_and_Bari) and ((is_child and ((Kokiri_Sword and (can_take_damage or Nuts or Magic_Meter or Boomerang)) or Sticks or can_use(Megaton_Hammer))) or (is_adult and (can_take_damage or Nuts or Hookshot or Bow or Megaton_Hammer or Magic_Meter or can_use(Sticks))) or Bombs or ((Nuts or can_use(Boomerang)) and has_bombchus) or can_use(Dins_Fire))",
    "can_kill_tailsparan": "has_soul(Tailpasaran) and ((is_child and ((Kokiri_Sword and (Magic_Meter or can_take_damage)) or Sticks or Boomerang or can_use(Megaton_Hammer))) or (is_adult and (Magic_Meter or can_take_damage or Megaton_Hammer or can_use(Sticks) or can_use(Boomerang))))",
    "can_kill_stinger": "has_soul(Stinger) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Bombs or can_use(Megaton_Hammer))",
    "can_kill_tektite": "has_soul(Tektite) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Bombs or can_use(Megaton_Hammer))",
    "can_kill_skulltula": "has_soul(Skulltula) and (is_adult or Slingshot or Sticks or Kokiri_Sword or Bombs or can_use(Dins_Fire) or can_use(Megaton_Hammer))",
    "can_kill_wolfos": "has_soul(Wolfos) and (is_adult or Slingshot or Sticks or Kokiri_Sword or can_use(Dins_Fire) or can_use(Megaton_Hammer))",
    "can_kill_redead": "has_soul(Redead_and_Gibdo) and (is_adult or Sticks or Kokiri_Sword or can_use(Dins_Fire) or can_use(Megaton_Hammer))",
    "can_kill_keese": "has_soul(Keese) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Boomerang or (Nuts and Bombs) or can_use(Megaton_Hammer))",
    "can_kill_keese_stationary": "has_soul(Keese) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Boomerang or Bombs or can_use(Megaton_Hammer))",
    "can_kill_scrub": "has_soul(Deku_Scrub) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Boomerang or can_use(Dins_Fire) or (Nuts and Bombs) or can_use(Megaton_Hammer))",
    "can_kill_blue_bubble": "has_soul(Bubble) and (Bombs or (is_adult and (Nuts or Hylian_Shield or Mirror_Shield or Hookshot or Megaton_Hammer or Bow or can_use(Boomerang))) or (is_child and (can_use(Megaton_Hammer) or Sticks or Kokiri_Sword or Slingshot)))",
    "can_kill_green_bubble": "has_soul(Bubble) and (is_adult or Bombs or Sticks or Kokiri_Sword or Slingshot or can_use(Megaton_Hammer))",
    "can_kill_floormaster": "has_soul(Floormaster) and (is_adult or Slingshot or Sticks or Kokiri_Sword or Bombs or has_bombchus or can_use(Dins_Fire) or can_use(Megaton_Hammer))",
    "can_kill_wallmaster": "has_soul(Wallmaster) and (is_adult or can_child_damage)",
    "can_kill_like_like": "has_soul(Like_Like) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Bombs or can_use(Dins_Fire) or can_use(Megaton_Hammer))",
    "can_kill_lizalfos": "has_soul(Lizalfos_and_Dinalfos) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Bombs or can_use(Megaton_Hammer))",
    "can_kill_lizalfos_with_bombs": "has_soul(Lizalfos_and_Dinalfos) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Bombs or can_use(Megaton_Hammer))",
    "can_kill_dinolfos": "has_soul(Lizalfos_and_Dinalfos) and (is_adult or Kokiri_Sword or Sticks or (Slingshot and Nuts) or can_use(Megaton_Hammer))",
    "can_kill_deku_baba": "has_soul(Deku_Baba) and (Kokiri_Sword or can_use(Fire_Arrows) or can_use(Ice_Arrows) or can_use(Light_Arrows) or (blue_fire_arrows and can_use(Blue_Fire_Arrows)))",
    "can_kill_withered_deku_baba": "has_soul(Deku_Baba) and (is_adult or Kokiri_Sword or Boomerang)",
    "can_kill_dodongo": "has_soul(Dodongo) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Bombs or can_use(Megaton_Hammer))",
    "can_kill_dodongo_with_bomb_flower": "has_soul(Dodongo) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Bombs or Progressive_Strength_Upgrade or can_use(Megaton_Hammer))",
    "can_kill_gohma_larva": "has_soul(Gohma_Larvae) and (is_adult or can_child_attack)",
    "can_kill_baby_dodongo": "has_soul(Baby_Dodongo) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Boomerang or Bombs or can_use(Megaton_Hammer))",
    "can_kill_stalfos": "has_soul(Stalfos) and (is_adult or Kokiri_Sword or can_use(Megaton_Hammer))",
    "can_kill_peahat": "has_soul(Peahat) and is_child and (Sticks or Kokiri_Sword or Slingshot or Bombs or can_use(Dins_Fire) or can_use(Megaton_Hammer))",
    "can_kill_flying_peahat": "has_soul(Peahat) and is_child and (Slingshot or can_use(Dins_Fire))",
    "can_kill_iron_knuckle": "has_soul(Iron_Knuckle) and (is_adult or Bombs or Kokiri_Sword or (Sticks and Slingshot) or can_use(Megaton_Hammer))",
    "can_kill_guay": "has_soul(Guay) and (is_adult or Kokiri_Sword or Sticks or Slingshot or Boomerang or can_use(Dins_Fire) or can_use(Megaton_Hammer))",
    "can_kill_flare_dancer": "has_soul(Flare_Dancer) and (Bombs or can_use(Megaton_Hammer) or can_use(Hookshot)) and (is_adult or Sticks or Kokiri_Sword or can_use(Megaton_Hammer))",
    "can_kill_torch_slug": "has_soul(Torch_Slug) and (is_adult or Sticks or Kokiri_Sword or Bombs or can_use(Megaton_Hammer))",
    "can_kill_freezard": "has_soul(Freezard) and (is_adult or Kokiri_Sword or Sticks or Bombs or can_use(Dins_Fire) or can_use(Megaton_Hammer))"
}"#;

    const ALLOWED: &[(&str, Dir, &str)] = &[
        ("can_kill_baby_dodongo", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_beamos", Dir::Broader, "the hammer and Din's Fire are in, seen in the remake, 4 Dec 2026"),
        ("can_kill_biri", Dir::Both, "the kill data of 7 Dec 2026 (the user's kill-sitting sightings, data/enemy-evidence/kill-notes.json in modkit) moves the sword and other weapons both ways; adults count by age; the Nuts, Magic_Meter, can_take_damage and Nuts-with-bombchus ways are gone (not weapons)"),
        ("can_kill_blue_bubble", Dir::Both, "Nuts way gone; the kind's booleans give any age the sword, the Boomerang and the shield ways, which upstream gave one age only"),
        ("can_kill_deku_baba", Dir::Both, "the three magic-arrow ways are gone (bow unknown); the hammer is in on a sighting; adults count with a sword"),
        ("can_kill_dinolfos", Dir::Both, "the Slingshot-with-Nuts way is gone and adults count with a sword; Din's Fire is in, seen in the remake, 4 Dec 2026"),
        ("can_kill_dodongo", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_flare_dancer", Dir::Both, "Bombs are in and the sword is out, seen in the remake; the stun-then-hit pair is gone, and the Hookshot way with it, since no Hookshot kill is seen"),
        ("can_kill_floormaster", Dir::Narrower, "adult counts with a sword, weapons age-aware; the bombchus way is gone"),
        ("can_kill_flying_peahat", Dir::Broader, "upstream says child only; an adult now counts with the weapons the kind's booleans name"),
        ("can_kill_freezard", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_gohma_larva", Dir::Narrower, "adult counts with a sword, weapons age-aware (can_child_attack expanded)"),
        ("can_kill_green_bubble", Dir::Narrower, "the hammer is out on the Bubble_Green_Haribote sighting that it survives it; adults count with a sword"),
        ("can_kill_guay", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_iron_knuckle", Dir::Narrower, "the Sticks-with-Slingshot way is gone; adults count with a sword"),
        ("can_kill_keese", Dir::Narrower, "the Nuts-with-Bombs way is gone; adults count with a sword"),
        ("can_kill_like_like", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_lizalfos", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_octorok", Dir::Broader, "the Mirror Shield, the Hylian Shield for a child, the hammer and the sword (sightings of 7 Dec 2026, data/enemy-evidence/kill-notes.json in modkit) now count; nothing upstream gave is lost"),
        ("can_kill_peahat", Dir::Broader, "upstream says child only; an adult now counts with the weapons the kind's booleans name"),
        ("can_kill_redead", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_scrub", Dir::Narrower, "the Nuts-with-Bombs way is gone; adults count with a sword"),
        ("can_kill_skulltula", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_stalfos", Dir::Both, "adults count with a sword; Din's Fire is in, seen in the remake, 4 Dec 2026"),
        ("can_kill_stinger", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_tailsparan", Dir::Both, "the kill data of 7 Dec 2026 (the user's kill-sitting sightings, data/enemy-evidence/kill-notes.json in modkit) moves the sword and other weapons both ways; adults count by age; the Magic_Meter and can_take_damage ways are gone (not weapons)"),
        ("can_kill_tektite", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_torch_slug", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
        ("can_kill_wallmaster", Dir::Narrower, "adult counts with a sword, weapons age-aware (can_child_damage expanded); the Stick and Slingshot ways of a child follow the kill data of 7 Dec 2026 (data/enemy-evidence/kill-notes.json in modkit)"),
        ("can_kill_withered_deku_baba", Dir::Narrower, "adults count with a sword, weapons age-aware; the hammer is in on a sighting, which changes nothing (an adult counted by age, a child cannot swing it)"),
        ("can_kill_wolfos", Dir::Narrower, "adult counts with a sword, weapons age-aware"),
    ];

    const NEW: &[(&str, &str, &str)] = &[
        ("can_kill_dark_link", "no upstream helper: Dark Link is placed only by the enemy randomizer", "has_sword or can_use(Megaton_Hammer)"),
        ("can_kill_big_octo", "no upstream helper: Big Octo is placed only by the enemy randomizer", "(has_sword and can_use(Boomerang))"),
        ("can_kill_meg", "no upstream helper: Meg is placed only by the enemy randomizer", "Bombs or (has_sword and can_use(Boomerang)) or (has_sword and can_use(Slingshot))"),
        ("can_kill_gerudo_fighter", "no upstream helper: our Gerudo fighter, with the thief she copies, is placed only by the enemy randomizer", "has_sword or can_use(Megaton_Hammer)"),
    ];

    fn new(f: &str) -> bool {
        NEW.iter().any(|n| n.0 == f)
    }

    const ADULT_ONLY: &[&str] = &[
        "can_kill_baby_dodongo",
        "can_kill_dodongo",
        "can_kill_freezard",
        "can_kill_gohma_larva",
        "can_kill_green_bubble",
        "can_kill_guay",
        "can_kill_like_like",
        "can_kill_lizalfos",
        "can_kill_redead",
        "can_kill_skulltula",
        "can_kill_stinger",
        "can_kill_tektite",
        "can_kill_torch_slug",
        "can_kill_withered_deku_baba",
        "can_kill_wolfos",
    ];

    const WORDS: &[(&str, &[&str])] = &[
        ("Kokiri_Sword", &["Kokiri Sword"]),
        ("has_sword", &["Kokiri Sword", "Master Sword", "Biggoron Sword", "Giants Knife"]),
        ("Bombs", &["Bomb Bag"]),
        ("has_bombchus", &["Bombchu Bag", "Bombchu Drop"]),
        ("Nuts", &["Deku Nut Drop"]),
        ("Sticks", &["Deku Stick Drop"]),
        ("Slingshot", &["Slingshot"]),
        ("Boomerang", &["Boomerang"]),
        ("Megaton_Hammer", &["Megaton Hammer"]),
        ("Dins_Fire", &["Dins Fire", "Magic Meter"]),
        ("Magic_Meter", &["Magic Meter"]),
        ("can_take_damage", &["Nayrus Love"]),
        ("Bow", &["Bow"]),
        ("Hookshot", &["Progressive Hookshot"]),
        ("Deku_Shield", &["Deku Shield"]),
        ("Hylian_Shield", &["Hylian Shield"]),
        ("Mirror_Shield", &["Mirror Shield"]),
        ("Fire_Arrows", &["Fire Arrows", "Bow", "Magic Meter"]),
        ("Ice_Arrows", &["Ice Arrows", "Bow", "Magic Meter"]),
        ("Light_Arrows", &["Light Arrows", "Bow", "Magic Meter"]),
        ("can_child_damage", &["Slingshot", "Boomerang", "Deku Stick Drop", "Kokiri Sword", "Bomb Bag", "Dins Fire", "Magic Meter", "Megaton Hammer"]),
        ("can_child_attack", &["Slingshot", "Boomerang", "Deku Stick Drop", "Kokiri Sword", "Bomb Bag", "Dins Fire", "Magic Meter", "Megaton Hammer"]),
    ];

    fn world(shuffle: bool, ohko: bool) -> World {
        let d: Data = Data::load().unwrap();
        let mut over: Vec<(&str, &str)> = vec![(KEY, ON)];
        if ohko {
            over.push(("damage_multiplier", "ohko"));
        }
        let mut s: Spec = crate::slice::logic::spec(&d, &over).unwrap();
        s.settings.set_bool("shuffle_master_sword", shuffle);
        s.add_helpers(&OLD_TEXT.replace("\"can_kill_", "\"old_can_kill_")).unwrap();
        let mut rows: Vec<String> = Vec::new();
        for (f, _) in families(ed::data().unwrap()).unwrap().into_iter().filter(|x| !new(&x.0)) {
            rows.push(format!("\"new {f}\": \"{f}\", \"old {f}\": \"old_{f}\""));
        }
        s.add_regions(&format!("[{{\"region_name\": \"Kill Table\", \"locations\": {{{}}}}}]", rows.join(", "))).unwrap();
        crate::slice::logic::world_from(s).unwrap()
    }

    fn says(w: &World, name: &str, cnt: &[u32], age: Age) -> bool {
        let l: &crate::world::Loc = &w.locs[w.loc(name).unwrap()];
        let c: Ctx = Ctx { cnt, age: Some(age), tod: 0, region: l.region, q: None };
        l.rule.always || (!l.rule.never && eval(&l.rule.node, &c))
    }

    fn universe(old: &str, new: &str) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for (word, items) in WORDS {
            if old.contains(word) || new.contains(word) {
                for i in *items {
                    if !out.contains(i) {
                        out.push(i);
                    }
                }
            }
        }
        out
    }

    #[test]
    fn every_generated_can_kill_helper_matches_the_old_text_except_where_the_allow_list_says_why() {
        let old: crate::logic_json::Json = crate::logic_json::parse(OLD_TEXT).unwrap();
        let d: &ed::Data = ed::data().unwrap();
        let fams: Tree<String, Vec<&Kind>> = families(d).unwrap();
        assert_eq!(fams.len(), 36);
        assert!(ALLOWED.iter().all(|a| fams.contains_key(a.0) && !a.2.is_empty() && !new(a.0)));
        assert!(ALLOWED.iter().all(|a| a.0.starts_with(PREFIX)) && ALLOWED.len() < fams.len());
        for (f, why, text) in NEW {
            assert!(fams.contains_key(*f) && old.get(f).is_none() && !why.is_empty(), "{f}");
            assert_eq!(rule(f, &fams[*f]).unwrap(), *text, "{f}");
        }
        let mut checked: usize = 0;
        let mut tally: Tree<String, (usize, usize, String, String, usize)> = Tree::new();
        for (shuffle, ohko) in [(false, false), (true, false), (false, true), (true, true)] {
            let w: World = world(shuffle, ohko);
            for (f, ks) in fams.iter().filter(|x| !new(x.0)) {
                let old_text: &str = old.get(f).and_then(|x| x.as_str()).unwrap();
                let new_text: String = rule(f, ks).unwrap();
                if ohko && !old_text.contains("can_take_damage") && !new_text.contains("can_take_damage") {
                    continue;
                }
                let items: Vec<&str> = universe(old_text, &new_text);
                assert!(items.len() <= 16, "{f}: {items:?}");
                let ids: Vec<ItemId> = items.iter().map(|n| w.item(n).unwrap_or_else(|| panic!("{n}"))).collect();
                let (new_name, old_name): (String, String) = (format!("new {f}"), format!("old {f}"));
                let t: &mut (usize, usize, String, String, usize) = tally.entry(f.clone()).or_default();
                for age in [Age::Child, Age::Adult] {
                    for m in 0u32..(1u32 << items.len()) {
                        let mut cnt: Vec<u32> = vec![0; w.items.names.len()];
                        for (b, id) in ids.iter().enumerate() {
                            cnt[*id] = (m >> b) & 1;
                        }
                        let (o, n): (bool, bool) = (says(&w, &old_name, &cnt, age), says(&w, &new_name, &cnt, age));
                        checked += 1;
                        let have: Vec<&&str> = items.iter().enumerate().filter(|(b, _)| (m >> b) & 1 == 1).map(|x| x.1).collect();
                        t.4 += usize::from(o != n && !ohko && !(age == Age::Adult && shuffle));
                        if o && !n {
                            t.0 += 1;
                            if t.2.is_empty() {
                                t.2 = format!("{} shuffle {shuffle} ohko {ohko} {have:?}", age.name());
                            }
                        }
                        if n && !o {
                            t.1 += 1;
                            if t.3.is_empty() {
                                t.3 = format!("{} shuffle {shuffle} ohko {ohko} {have:?}", age.name());
                            }
                        }
                    }
                }
            }
        }
        let mut problems: Vec<String> = Vec::new();
        let mut differing: usize = 0;
        for (f, (narrow, broad, ex_n, ex_b, other)) in &tally {
            let dir: Option<Dir> = ALLOWED.iter().find(|a| a.0 == f).map(|a| a.1);
            let seen: Option<Dir> = match (*narrow > 0, *broad > 0) {
                (false, false) => None,
                (true, false) => Some(Dir::Narrower),
                (false, true) => Some(Dir::Broader),
                (true, true) => Some(Dir::Both),
            };
            println!("{f}: {seen:?} (narrower in {narrow} states, broader in {broad}); first narrower: {ex_n}; first broader: {ex_b}");
            differing += usize::from(seen.is_some());
            if ADULT_ONLY.contains(&f.as_str()) && *other > 0 {
                problems.push(format!("{f}: listed as differing only for an adult without a sword under shuffle_master_sword, yet {other} other states differ"));
            }
            if dir != seen {
                problems.push(format!("{f}: the allow-list says {dir:?}, the truth table says {seen:?}; narrower {ex_n}; broader {ex_b}"));
            }
        }
        println!("{checked} states compared, {differing} of {} helpers differ", fams.len());
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn a_helper_is_generated_from_the_weapons_every_kind_of_its_family_takes() {
        let d: &ed::Data = ed::data().unwrap();
        let fams: Tree<String, Vec<&Kind>> = families(d).unwrap();
        assert_eq!(rule("can_kill_beamos", &fams["can_kill_beamos"]).unwrap(), "has_soul(Beamos) and (Bombs or can_use(Megaton_Hammer) or can_use(Dins_Fire))");
        assert_eq!(rule("can_kill_wolfos", &fams["can_kill_wolfos"]).unwrap(), "has_soul(Wolfos) and (has_sword or can_use(Sticks) or can_use(Slingshot) or can_use(Megaton_Hammer) or can_use(Dins_Fire))");
        assert_eq!(rule("can_kill_octorok", &fams["can_kill_octorok"]).unwrap(), format!("has_soul(Octorok) and (has_sword or can_use(Boomerang) or can_use(Slingshot) or can_use(Megaton_Hammer) or can_use(Hookshot) or {SHIELD} or can_use(Bow))"));
        assert_eq!(rule("can_kill_flare_dancer", &fams["can_kill_flare_dancer"]).unwrap(), "has_soul(Flare_Dancer) and (Bombs or can_use(Megaton_Hammer))");
        assert!(!rule("can_kill_wolfos", &fams["can_kill_wolfos"]).unwrap().contains("can_take_damage"));
        assert_eq!(fams["can_kill_octorok"].iter().map(|k| k.dies_by.sword).collect::<Vec<Option<bool>>>(), vec![Some(true)]);
        for (f, ks) in &fams {
            let text: String = pair_terms(ks).iter().fold(rule(f, ks).unwrap(), |t, p| t.replace(p.as_str(), ""));
            for (name, pick, term) in WEAPONS {
                let all: bool = ks.iter().all(|k| pick(&k.dies_by) == Some(true));
                assert_eq!(text.contains(term), all, "{f}: {name}");
            }
        }
        let j: crate::json::Json = crate::json::parse(&helpers().unwrap()).unwrap();
        assert_eq!(j.as_obj().unwrap().len(), fams.len() + 1);
    }

    fn pair_world() -> World {
        let d: Data = Data::load().unwrap();
        let mut s: Spec = crate::slice::logic::spec(&d, &[(KEY, ON)]).unwrap();
        s.add_regions("[{\"region_name\": \"Kill Table\", \"locations\": {\"new can_kill_big_octo\": \"can_kill_big_octo\", \"new can_kill_meg\": \"can_kill_meg\"}}]").unwrap();
        crate::slice::logic::world_from(s).unwrap()
    }

    fn with(w: &World, items: &[&str]) -> Vec<u32> {
        let mut cnt: Vec<u32> = vec![0; w.items.names.len()];
        for n in items {
            cnt[w.item(n).unwrap_or_else(|| panic!("{n}"))] = 1;
        }
        cnt
    }

    #[test]
    fn big_octos_helper_needs_both_the_boomerang_and_a_sword_and_neither_alone_passes() {
        let fams: Tree<String, Vec<&Kind>> = families(ed::data().unwrap()).unwrap();
        assert_eq!(pairs(&fams["can_kill_big_octo"]), vec![[0, 2]]);
        let w: World = pair_world();
        let octo = |items: &[&str], age: Age| -> bool { says(&w, "new can_kill_big_octo", &with(&w, items), age) };
        assert!(octo(&["Kokiri Sword", "Boomerang"], Age::Child));
        assert!(!octo(&["Kokiri Sword"], Age::Child) && !octo(&["Boomerang"], Age::Child) && !octo(&[], Age::Child));
        assert!(octo(&["Kokiri Sword", "Boomerang", "Megaton Hammer", "Bow", "Progressive Hookshot", "Bomb Bag", "Slingshot", "Deku Stick Drop", "Deku Shield"], Age::Child));
        assert!(!octo(&["Megaton Hammer", "Bow", "Progressive Hookshot"], Age::Adult) && !octo(&["Kokiri Sword", "Bomb Bag", "Slingshot", "Deku Stick Drop", "Deku Shield"], Age::Child));
        let meg = |items: &[&str], age: Age| -> bool { says(&w, "new can_kill_meg", &with(&w, items), age) };
        assert!(meg(&["Kokiri Sword", "Slingshot"], Age::Child) && meg(&["Kokiri Sword", "Boomerang"], Age::Child) && meg(&["Bomb Bag"], Age::Child));
        assert!(!meg(&["Kokiri Sword"], Age::Child) && !meg(&["Slingshot", "Boomerang"], Age::Child) && !meg(&["Megaton Hammer"], Age::Adult));
    }

    #[test]
    fn a_pair_joins_a_family_helper_only_when_every_kind_of_the_family_takes_it_and_never_beside_its_own_single() {
        let d: &ed::Data = ed::data().unwrap();
        let octo: &Kind = d.kind("Enemy_MiddleBoss_BigOcto").unwrap();
        let wolfos: &Kind = d.kind("Enemy_Wolfos").unwrap();
        let meg: &Kind = d.kind("Enemy_MiddleBoss_Poe_Meg").unwrap();
        let pair: Vec<String> = vec!["(has_sword and can_use(Boomerang))".to_string()];
        assert_eq!(pair_terms(&[octo, meg]), pair);
        assert_eq!(pair_terms(&[octo, wolfos]), pair, "a wolfos dies by the sword alone, so the pair kills it too");
        let bare: Kind = Kind { dies_by_combo: Vec::new(), ..meg.clone() };
        assert!(pair_terms(&[octo, &bare]).is_empty());
        assert_eq!(rule("x", &[octo, &bare]).unwrap(), "False");
        let both: Kind = Kind { dies_by_combo: vec![["sword", "boomerang"]], ..wolfos.clone() };
        assert!(pairs(&[&both]).is_empty(), "a wolfos dies by the sword alone, so the pair adds nothing");
    }

    type LJ = crate::logic_json::Json;

    fn helper_texts(s: &Spec) -> Tree<String, String> {
        let mut out: Tree<String, String> = Tree::new();
        for h in &s.helpers {
            if let LJ::Obj(fields) = h {
                for (k, v) in fields {
                    assert!(out.insert(k.clone(), format!("{v:?}")).is_none(), "{k} is defined twice");
                }
            }
        }
        out
    }

    fn ours(m: Tree<String, String>, file: &Tree<String, String>) -> Tree<String, String> {
        m.into_iter().filter(|(k, _)| file.contains_key(k) || k.starts_with(PREFIX) || k.as_str() == "has_sword").collect()
    }

    fn location_rule(files: &[LJ], name: &str) -> String {
        let mut found: Vec<String> = Vec::new();
        for f in files {
            for r in f.as_arr().into_iter().flatten() {
                if let Some(v) = r.get("locations").and_then(|l| l.get(name)) {
                    found.push(format!("{v:?}"));
                }
            }
        }
        assert_eq!(found.len(), 1, "{name}");
        found.remove(0)
    }

    #[test]
    fn with_the_enemy_randomizer_off_every_helper_and_the_two_grotto_rules_are_the_committed_files_and_with_it_on_the_generated_ones() {
        let d: Data = Data::load().unwrap();
        let file: Tree<String, String> = match crate::logic_json::parse(include_str!("../../../../data/logic/LogicHelpers.json")).unwrap() {
            LJ::Obj(fields) => fields.into_iter().map(|(k, v)| (k, format!("{v:?}"))).collect(),
            _ => panic!("LogicHelpers.json is not an object"),
        };
        let grottos: Vec<LJ> = vec![crate::logic_json::parse(include_str!("../../../../data/logic/World/Overworld/Grottos.json")).unwrap()];
        let off: Spec = crate::slice::logic::spec(&d, &[]).unwrap();
        assert_eq!(ours(helper_texts(&off), &file), file);
        assert!(file.keys().filter(|k| k.starts_with(PREFIX)).count() >= 30);
        assert!(!file.contains_key("has_sword"));
        for (name, _) in GROTTOS {
            assert_eq!(location_rule(&off.regions, name), location_rule(&grottos, name), "{name}");
        }
        assert!(location_rule(&grottos, GROTTOS[0].0).contains("can_kill_scrub") && location_rule(&grottos, GROTTOS[1].0).contains("can_kill_octorok"));
        let on: Spec = crate::slice::logic::spec(&d, &[(KEY, ON)]).unwrap();
        let made: Tree<String, String> = match crate::logic_json::parse(&helpers().unwrap()).unwrap() {
            LJ::Obj(fields) => fields.into_iter().map(|(k, v)| (k, format!("{v:?}"))).collect(),
            _ => panic!("the generated helpers are not an object"),
        };
        let mut want: Tree<String, String> = file.into_iter().filter(|(k, _)| !k.starts_with(PREFIX)).collect();
        want.extend(made.clone());
        assert_eq!(ours(helper_texts(&on), &want), want);
        assert_eq!(made.len(), families(ed::data().unwrap()).unwrap().len() + 1);
        for (name, rule) in GROTTOS {
            assert_eq!(location_rule(&on.regions, name), format!("{:?}", LJ::Str(rule.to_string())), "{name}");
        }
    }

    #[test]
    fn every_can_kill_name_the_world_files_use_is_a_generated_helper() {
        let fams: Tree<String, Vec<&Kind>> = families(ed::data().unwrap()).unwrap();
        let mut used: Vec<String> = Vec::new();
        for t in crate::slice::world_files::all() {
            let mut rest: &str = t;
            while let Some(i) = rest.find(PREFIX) {
                let tail: &str = &rest[i..];
                let n: usize = tail.find(|c: char| !(c.is_ascii_lowercase() || c == '_')).unwrap_or(tail.len());
                let name: String = tail[..n].to_string();
                if !used.contains(&name) {
                    used.push(name);
                }
                rest = &tail[n..];
            }
        }
        used.sort();
        println!("used by the world files: {used:?}");
        assert!(used.len() >= 4, "{used:?}");
        for u in &used {
            assert!(fams.contains_key(u), "{u} is used in data/logic/World but not generated");
        }
    }
}
