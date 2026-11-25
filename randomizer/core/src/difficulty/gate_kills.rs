use crate::json::Json;

pub const ADULT: &str = "is_adult";
pub const WIDE: &str = "has_explosives";
pub const NARROW: &[&str] = &["Bombs", "has_bombchus"];
pub const NUT_BOMB: &str = "(Nuts and has_explosives)";
pub const SAFE_NODE: &str = "ActorLogicSimpleActor";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Files,
    Research,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kill {
    pub gyaml: &'static str,
    pub helper: &'static str,
    pub child: &'static [&'static str],
    pub source: Source,
    pub place: bool,
}

const fn row(gyaml: &'static str, helper: &'static str, child: &'static [&'static str], place: bool) -> Kill {
    Kill { gyaml, helper, child, source: Source::Files, place }
}

pub const RATE_NAMES: &[(&str, &str)] = &[
    ("Kokiri_Sword", "SmallWeapon"),
    (ADULT, "SmallWeapon"),
    ("Slingshot", "SlingshotBullet"),
    ("Boomerang", "Boomerang"),
    ("Bombs", "Bomb"),
    (WIDE, "Bomb"),
    (NUT_BOMB, "Bomb"),
    ("can_use(Dins_Fire)", "Fire"),
];

pub fn rate_name(alt: &str) -> Option<&'static str> {
    RATE_NAMES.iter().find(|r| r.0 == alt).map(|r| r.1)
}

pub const KILLS: &[Kill] = &[
    row("Enemy_Wolfos", "kill_wolfos", &["Kokiri_Sword", "Slingshot", "can_use(Dins_Fire)"], true),
    row("Enemy_ReDead", "kill_redead", &["Kokiri_Sword", "can_use(Dins_Fire)"], true),
    row("Enemy_TorchSlug", "kill_torch_slug", &["Kokiri_Sword", "Bombs"], true),
    row("Enemy_LikeLike", "kill_like_like", &["Kokiri_Sword", "Slingshot", "Bombs", "can_use(Dins_Fire)"], false),
    row("Enemy_Tektite_Red", "kill_red_tektite", &["Kokiri_Sword", "Slingshot", "has_explosives"], true),
    row("Enemy_Bubble_Green", "kill_green_bubble", &["Kokiri_Sword", "Slingshot", "Bombs"], true),
    row("Enemy_Dodongo", "kill_dodongo", &["Kokiri_Sword", "Slingshot", "has_explosives"], true),
    row("Enemy_BabyDodongo", "kill_baby_dodongo", &["Kokiri_Sword", "Slingshot", "Boomerang", "has_explosives"], true),
    row("Enemy_Keese", "kill_keese", &["Kokiri_Sword", "Slingshot", "Boomerang", NUT_BOMB], true),
    row("Enemy_Stinger", "kill_stinger", &["Kokiri_Sword", "Slingshot", "has_explosives"], false),
    row("Enemy_Stalfos", "kill_stalfos", &["Kokiri_Sword"], false),
    row("Enemy_Dinolfos", "kill_dinolfos", &["Kokiri_Sword"], false),
    row("Enemy_Floormaster", "kill_floormaster", &["Kokiri_Sword"], false),
    row("Enemy_Floormaster_Truth", "kill_unseen_floormaster", &["Kokiri_Sword"], false),
    row("Enemy_Freezard_Fixed", "kill_freezard", &["has_explosives", "can_use(Dins_Fire)"], false),
];

pub const NEVER: &[(&str, &str)] = &[
    ("Enemy_Floormaster", "its body cannot be hurt while it is split and it regrows from its hands: seen in the game, the room stayed shut"),
    ("Enemy_Leever", "cannot be hurt while burrowed: seen in the game, the room waits"),
    ("Enemy_Wallmaster", "carries Link to the entrance and counts as alive while it is gone"),
    ("Enemy_Anubis", "only fire kills it"),
    ("Enemy_TrickyDoor", "does not die by losing life"),
    ("Enemy_FlyingPot", "does not die by losing life"),
    ("Enemy_CrazyFloorTile", "does not die by losing life"),
    ("Enemy_DeadHand", "a fight of several parts"),
    ("Enemy_Poe_Amy", "a Poe sister with her own flags"),
    ("Enemy_Poe_Beth", "a Poe sister with her own flags"),
    ("Enemy_Poe_Joelle", "a Poe sister with her own flags"),
    ("Enemy_Poe_Meg", "a Poe sister with her own flags"),
    ("Enemy_DungeonBoss", "a boss"),
    ("Enemy_MiddleBoss", "a miniboss"),
    ("Enemy_LikeLike", "takes a shield or tunic the logic may need afterwards"),
    ("Enemy_Octorok", "lives in water and needs a ranged or shield kill"),
    ("Enemy_Skullwalltula", "its placement is turned onto a wall"),
];
pub const KEPT_ROOMS: &[(&str, &str)] = &[
    ("SpiritTemple/SpiritTemple_Level_Room_23_Prefab_b55c", "the Armos step-switch room: its module reads IsSleep, which only an Armos node has"),
    ("InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_11_Prefab_3361", "a Jabu tentacle room: its module reads IsWaitState, which only a tentacle node has"),
    ("InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_08_Prefab_da71", "a Jabu tentacle room: its module reads IsWaitState"),
    ("InsideJabuJabuBelly/InsideJabuJabuBelly_Level_Room_10_Prefab_5540", "a Jabu tentacle room: its module reads IsWaitState"),
];

pub fn never(gyaml: &str) -> bool {
    NEVER.iter().any(|n| gyaml.starts_with(n.0))
}

pub fn of(gyaml: &str) -> Option<&'static Kill> {
    KILLS.iter().find(|k| k.gyaml == gyaml)
}

pub fn pool() -> Vec<&'static str> {
    KILLS.iter().filter(|k| k.place && !never(k.gyaml)).map(|k| k.gyaml).collect()
}

pub fn rule(k: &Kill) -> String {
    format!("{ADULT} or {}", k.child.join(" or "))
}

pub fn helpers() -> String {
    let mut j: Json = Json::obj();
    for k in KILLS {
        j.put(k.helper, Json::from(rule(k).as_str()));
    }
    j.pretty()
}

fn has(k: &Kill, alt: &str) -> bool {
    k.child.contains(&alt) || ((NARROW.contains(&alt) || alt == NUT_BOMB) && k.child.contains(&WIDE))
}

pub fn covers(old: &Kill, new: &Kill) -> bool {
    old.child.iter().all(|a| has(new, a))
}

pub fn term(kinds: &[&str]) -> Option<String> {
    let mut hs: Vec<&'static str> = Vec::new();
    for g in kinds {
        hs.push(of(g)?.helper);
    }
    hs.sort();
    hs.dedup();
    if hs.is_empty() { None } else { Some(hs.join(" and ")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::lottery::{find, Doc, Slot};
    use crate::difficulty::{horde, hurt, swap};
    use crate::murmur::murmur3_32;

    #[test]
    fn every_kind_that_may_be_placed_is_sword_only_and_has_one_clean_death() {
        let p: Vec<&str> = pool();
        assert!(p.len() >= 8, "{p:?}");
        for g in &p {
            let k: &Kill = of(g).unwrap();
            assert_eq!(k.child[0], "Kokiri_Sword", "{g}");
            assert_eq!(swap::beat(g), swap::Beat::Blade, "{g}");
            assert!(swap::class(g).is_some(), "{g}");
            assert!(!g.contains("AlwaysRespawn") && !horde::NEVER.iter().any(|n| g.starts_with(n)), "{g}");
            assert!(!never(g) && !["Enemy_Dekubaba", "Enemy_Biri", "Enemy_Poe"].contains(g), "{g}");
        }
    }

    #[test]
    fn helper_names_are_new_and_unique() {
        let old: &str = include_str!("../../../../data/logic/LogicHelpers.json");
        let shims: &str = include_str!("../../../../data/logic/shims.json");
        for (i, k) in KILLS.iter().enumerate() {
            assert!(!old.contains(&format!("\"{}\"", k.helper)) && !shims.contains(&format!("\"{}\"", k.helper)), "{}", k.helper);
            assert!(KILLS.iter().skip(i + 1).all(|o| o.helper != k.helper && o.gyaml != k.gyaml), "{}", k.helper);
            assert!(k.helper.starts_with("kill_") && !k.child.is_empty());
        }
        let j: crate::json::Json = crate::json::parse(&helpers()).unwrap();
        assert_eq!(j.get("kill_wolfos").and_then(|x| x.as_str()), Some("is_adult or Kokiri_Sword or Slingshot or can_use(Dins_Fire)"));
    }

    #[test]
    fn a_replacement_covers_the_old_kind_only_when_every_way_to_kill_it_still_works() {
        let stinger: &Kill = of("Enemy_Stinger").unwrap();
        assert!(covers(stinger, of("Enemy_Tektite_Red").unwrap()));
        assert!(!covers(stinger, of("Enemy_Keese").unwrap()));
        assert!(covers(of("Enemy_Keese").unwrap(), of("Enemy_BabyDodongo").unwrap()));
        assert!(!covers(stinger, of("Enemy_Wolfos").unwrap()));
        assert!(!covers(stinger, of("Enemy_LikeLike").unwrap()));
        assert!(never("Enemy_Floormaster_Truth") && never("Enemy_Leever_Fixed") && never("Enemy_LikeLike") && !never("Enemy_Wolfos"));
        assert!(KILLS.iter().all(|k| !k.place || !never(k.gyaml)));
        assert!(covers(of("Enemy_TorchSlug").unwrap(), of("Enemy_Dodongo").unwrap()));
        assert!(!covers(of("Enemy_Freezard_Fixed").unwrap(), of("Enemy_Wolfos").unwrap()));
        for g in pool() {
            assert!(covers(of("Enemy_Stalfos").unwrap(), of(g).unwrap()), "{g}");
        }
        assert_eq!(term(&["Enemy_Wolfos", "Enemy_ReDead", "Enemy_Wolfos"]).as_deref(), Some("kill_redead and kill_wolfos"));
        assert_eq!(term(&["Enemy_Anubis"]), None);
        assert_eq!(term(&[]), None);
    }

    #[test]
    fn every_way_the_table_names_hurts_the_kind_in_the_games_damage_files() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(std::path::Path::new(&root)).unwrap();
        let mut lines: Vec<String> = Vec::new();
        for k in KILLS {
            let es: Vec<crate::sarc::Entry> = crate::sarc::parse(&rf.read_zs(&format!("Pack/Actor/{}.pack.zs", k.gyaml)).unwrap()).unwrap();
            let files: Vec<&crate::sarc::Entry> = es.iter().filter(|e| e.name.starts_with("Life/DamageParameters/")).collect();
            assert!(!files.is_empty(), "{}: no damage file in its pack", k.gyaml);
            let mut ways: Vec<&str> = vec![ADULT];
            ways.extend(k.child.iter().copied());
            let mut zero: Vec<&str> = Vec::new();
            for f in &files {
                let d: Doc = Doc::open(&f.data).unwrap();
                let top: Vec<(String, Slot)> = d.map(d.root().unwrap()).unwrap();
                let ext: Slot = find(&top, hurt::EXTERNAL).unwrap();
                let rates: Vec<(u32, Slot)> = d.hash(find(&d.map(ext).unwrap(), hurt::RATES).unwrap()).unwrap();
                for (h, s) in &rates {
                    if f32::from_bits(s.val) == 0.0
                        && let Some(n) = RATE_NAMES.iter().map(|r| r.1).find(|n| murmur3_32(n.as_bytes(), 0) == *h)
                        && !zero.contains(&n)
                    {
                        zero.push(n);
                    }
                }
                for w in &ways {
                    let n: &str = rate_name(w).unwrap_or_else(|| panic!("{}: {w} has no damage name", k.gyaml));
                    let r: Option<&(u32, Slot)> = rates.iter().find(|e| e.0 == murmur3_32(n.as_bytes(), 0));
                    let v: f32 = r.map(|e| f32::from_bits(e.1.val)).unwrap_or_else(|| panic!("{}: {n} missing in {}", k.gyaml, f.name));
                    assert!(v > 0.0, "{}: the table counts {w}, but {} gives {n} the rate {v}", k.gyaml, f.name);
                }
            }
            assert_eq!(k.source, Source::Files, "{}", k.gyaml);
            zero.sort();
            lines.push(format!("{} ({} file(s)): every listed way hurts it; immune to {:?}", k.gyaml, files.len(), zero));
        }
        println!("{}", lines.join("
"));
        assert_eq!(lines.len(), KILLS.len());
    }

    fn top_terms(rule: &str) -> Vec<String> {
        let body: &str = rule.split_once(") and ").map(|x| x.1).unwrap_or(rule).trim();
        let inner: &str = body.strip_prefix('(').and_then(|b| b.strip_suffix(')')).unwrap_or(body);
        let mut out: Vec<String> = Vec::new();
        let mut depth: i32 = 0;
        let mut cur: String = String::new();
        let words: Vec<&str> = inner.split(' ').collect();
        for w in words {
            if depth == 0 && w == "or" {
                out.push(cur.trim().to_string());
                cur.clear();
                continue;
            }
            depth += w.matches('(').count() as i32 - w.matches(')').count() as i32;
            cur.push_str(w);
            cur.push(' ');
        }
        out.push(cur.trim().to_string());
        out
    }

    #[test]
    fn no_kill_row_is_broader_than_the_upstream_helper_it_parallels() {
        let old: crate::logic_json::Json = crate::logic_json::parse(include_str!("../../../../data/logic/LogicHelpers.json")).unwrap();
        let mut lines: Vec<String> = Vec::new();
        for k in KILLS {
            let up: String = match k.helper {
                "kill_red_tektite" => "can_kill_tektite".to_string(),
                "kill_unseen_floormaster" => "can_kill_floormaster".to_string(),
                h => format!("can_{h}"),
            };
            let rule: &str = old.get(&up).and_then(|x| x.as_str()).unwrap_or_else(|| panic!("{}: no upstream {up}", k.helper));
            let terms: Vec<String> = top_terms(rule);
            let mut ways: Vec<&str> = vec![ADULT];
            ways.extend(k.child.iter().copied());
            for w in &ways {
                assert!(terms.iter().any(|t| t == w), "{}: {w} is not one of the ways {up} allows ({terms:?})", k.helper);
            }
            lines.push(format!("{} within {up}", k.helper));
        }
        assert_eq!(top_terms("has_soul(Keese) and (is_adult or Boomerang or (Nuts and has_explosives))"), vec!["is_adult", "Boomerang", "(Nuts and has_explosives)"]);
        assert!(!top_terms("has_soul(Keese) and (is_adult or (Nuts and has_explosives))").contains(&WIDE.to_string()));
        println!("{}", lines.join("
"));
        assert_eq!(lines.len(), KILLS.len());
    }
}
