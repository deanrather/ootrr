use crate::json::Json;

pub const ADULT: &str = "is_adult";
pub const WIDE: &str = "has_explosives";
pub const NARROW: &[&str] = &["Bombs", "has_bombchus"];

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
    Kill { gyaml, helper, child, source: Source::Research, place }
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
    row("Enemy_Keese", "kill_keese", &["Kokiri_Sword", "Slingshot", "Boomerang", "has_explosives"], true),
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
    k.child.contains(&alt) || (NARROW.contains(&alt) && k.child.contains(&WIDE))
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
    use crate::difficulty::{horde, swap};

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
        assert!(covers(stinger, of("Enemy_Keese").unwrap()));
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
}
