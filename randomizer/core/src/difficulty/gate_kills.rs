use crate::difficulty::swap;
use crate::json::Json;

pub const SWORD: &str = "Kokiri_Sword";

pub const ADULT: &str = "is_adult";
pub const WIDE: &str = "Bombs";
pub const NUT_BOMB: &str = "(Nuts and Bombs)";
pub const CHILD: &str = "is_child";
pub const MINIS: &[&str] = &["Enemy_Stalfos", "Enemy_Dinolfos", "Enemy_IronKnuckle_Silver"];
pub const NEVER_FROM: &[&str] = &["Enemy_DungeonBoss", "Enemy_DeadHand"];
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
    pub adult: &'static [&'static str],
    pub child: &'static [&'static str],
    pub source: Source,
    pub place: bool,
}

const fn row(gyaml: &'static str, helper: &'static str, child: &'static [&'static str], place: bool) -> Kill {
    Kill { gyaml, helper, adult: &[], child, source: Source::Files, place }
}

const fn needs(gyaml: &'static str, helper: &'static str, adult: &'static [&'static str], child: &'static [&'static str], place: bool) -> Kill {
    Kill { gyaml, helper, adult, child, source: Source::Files, place }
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
    row("Enemy_Wolfos_White", "kill_white_wolfos", &["Kokiri_Sword", "Slingshot", "can_use(Dins_Fire)"], false),
    row("Enemy_ReDead", "kill_redead", &["Kokiri_Sword", "can_use(Dins_Fire)"], true),
    row("Enemy_TorchSlug", "kill_torch_slug", &["Kokiri_Sword", "Bombs"], true),
    row("Enemy_LikeLike", "kill_like_like", &["Kokiri_Sword", "Slingshot", "Bombs", "can_use(Dins_Fire)"], false),
    row("Enemy_Tektite_Red", "kill_red_tektite", &["Kokiri_Sword", "Slingshot", "Bombs"], true),
    row("Enemy_Tektite_Blue", "kill_blue_tektite", &["Kokiri_Sword", "Slingshot", "Bombs"], false),
    row("Enemy_Bubble_Green", "kill_green_bubble", &["Kokiri_Sword", "Slingshot", "Bombs"], true),
    row("Enemy_Dodongo", "kill_dodongo", &["Kokiri_Sword", "Slingshot", "Bombs"], true),
    row("Enemy_BabyDodongo", "kill_baby_dodongo", &["Kokiri_Sword", "Slingshot", "Boomerang", "Bombs"], true),
    row("Enemy_Keese", "kill_keese", &["Kokiri_Sword", "Slingshot", "Boomerang", NUT_BOMB], true),
    row("Enemy_Stinger", "kill_stinger", &["Kokiri_Sword", "Slingshot", "Bombs"], false),
    row("Enemy_Stalfos", "kill_stalfos", &["Kokiri_Sword"], true),
    row("Enemy_Dinolfos", "kill_dinolfos", &["Kokiri_Sword"], true),
    row("Enemy_IronKnuckle_Silver", "kill_iron_knuckle", &["Kokiri_Sword"], true),
    needs("Enemy_Beamos", "kill_beamos", &[WIDE], &[WIDE], true),
    row("Enemy_Floormaster", "kill_floormaster", &["Kokiri_Sword"], false),
    row("Enemy_Floormaster_Truth", "kill_unseen_floormaster", &["Kokiri_Sword"], false),
    row("Enemy_Freezard_Fixed", "kill_freezard", &["Bombs", "can_use(Dins_Fire)"], false),
    row("Enemy_Keese_Fire", "kill_fire_keese", &["Kokiri_Sword", "Slingshot", "Boomerang", NUT_BOMB], false),
    row("Enemy_Gibdo", "kill_gibdo", &["Kokiri_Sword", "can_use(Dins_Fire)"], false),
    row("Enemy_Lizalfos", "kill_lizalfos", &["Kokiri_Sword", "Slingshot"], true),
];

pub const ALL_ONLY: &[&str] = &["Enemy_Lizalfos"];
pub const CAPS: &[(&str, u32)] = &[("Enemy_Lizalfos", 2)];

pub fn room_cap(gyaml: &str) -> Option<u32> {
    CAPS.iter().find(|c| c.0 == gyaml).map(|c| c.1)
}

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
    ("DeadHandStage/DeadHandStage_53e5", "a map built for one Dead Hand fight (one of the game's fight stages): kept whole"),
    ("DinolfosStage/DinolfosStage_c652", "a map built for one Dinolfos fight (one of the game's fight stages): kept whole"),
    ("IronKnuckleBlackStage/IronKnuckleBlackStage_ba03", "a map built for one Iron Knuckle fight (one of the game's fight stages): kept whole"),
    ("IronKnuckleWhiteStage/IronKnuckleWhiteStage_938c", "a map built for one Iron Knuckle fight (one of the game's fight stages): kept whole"),
    ("StalfosStage/StalfosStage_2f76", "a map built for one Stalfos fight (one of the game's fight stages): kept whole"),
    ("StalfosWeakStage/StalfosWeakStage_497d", "a map built for one Stalfos fight (one of the game's fight stages): kept whole"),
    ("WolfosStage/WolfosStage_d936", "a map built for one Wolfos fight (one of the game's fight stages): kept whole"),
    ("WolfosWhiteStage/WolfosWhiteStage_92d3", "a map built for one White Wolfos fight (one of the game's fight stages): kept whole"),
    ("CrumblingGanonCastle/CrumblingGanonCastle_Prefab_235a", "the timed escape from the collapsing castle: its Stalfos return, and More enemies skips the map too"),
];

pub const BANNED: &[(&str, &str, &str)] = &[("SpiritTemple/", "Enemy_Stalfos", "Stalfos jump out of the child Spirit Temple clear room (Ship of Harkinian's rule); kept out of every Spirit Temple kill room, since which room is the child one is not in the gate data"), ("IceCavern/", "Enemy_Dodongo", "a Dodongo placed in the first Ice Cavern room was never created in the game (3 reads, 28 Nov), while a Wolfos and a silver Iron Knuckle in the same slot were; the room opened without it, so the seed only loses that enemy")];

pub fn banned(gate: &str, gyaml: &str) -> bool {
    BANNED.iter().any(|b| gate.starts_with(b.0) && gyaml == b.1)
}

pub fn never(gyaml: &str) -> bool {
    NEVER.iter().any(|n| gyaml.starts_with(n.0))
}

pub fn of(gyaml: &str) -> Option<&'static Kill> {
    KILLS.iter().find(|k| k.gyaml == gyaml)
}

pub fn pool() -> Vec<&'static str> {
    pool_in(false)
}

pub fn pool_in(all: bool) -> Vec<&'static str> {
    KILLS.iter().filter(|k| k.place && !never(k.gyaml) && (all || !ALL_ONLY.contains(&k.gyaml))).map(|k| k.gyaml).collect()
}

pub fn needs_items(k: &Kill) -> bool {
    !k.adult.is_empty()
}

pub fn blade(gyaml: &str) -> bool {
    of(gyaml).is_some_and(|k| !needs_items(k) && k.child.contains(&SWORD)) && !swap::TIMED_NOT.contains(&gyaml)
}

pub fn upstream(k: &Kill) -> String {
    match k.helper {
        "kill_red_tektite" | "kill_blue_tektite" => "can_kill_tektite".to_string(),
        "kill_unseen_floormaster" => "can_kill_floormaster".to_string(),
        "kill_fire_keese" => "can_kill_keese".to_string(),
        "kill_gibdo" => "can_kill_redead".to_string(),
        "kill_white_wolfos" => "can_kill_wolfos".to_string(),
        h => format!("can_{h}"),
    }
}

pub fn blade_helper(helper: &str) -> bool {
    KILLS.iter().any(|k| blade(k.gyaml) && upstream(k) == helper)
}

pub fn mini(gyaml: &str) -> bool {
    MINIS.contains(&gyaml)
}

pub fn rule(k: &Kill) -> String {
    if needs_items(k) {
        return format!("({ADULT} and ({})) or ({CHILD} and ({}))", k.adult.join(" or "), k.child.join(" or "));
    }
    format!("{ADULT} or {}", k.child.join(" or "))
}

pub fn helpers() -> String {
    let mut j: Json = Json::obj();
    for k in KILLS {
        j.put(k.helper, Json::from(rule(k).as_str()));
    }
    j.pretty()
}

fn has(ways: &[&str], alt: &str) -> bool {
    ways.contains(&alt) || (alt == NUT_BOMB && ways.contains(&WIDE))
}

pub fn covers(old: &Kill, new: &Kill) -> bool {
    let adult: bool = !needs_items(new) || (needs_items(old) && old.adult.iter().all(|a| has(new.adult, a)));
    adult && old.child.iter().all(|a| has(new.child, a))
}

fn split_top(s: &str, sep: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut depth: i32 = 0;
    let mut start: usize = 0;
    let mut i: usize = 0;
    while i < s.len() {
        match s.as_bytes()[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && s.is_char_boundary(i) && s[i..].starts_with(sep) {
            out.push(s[start..i].trim().to_string());
            i += sep.len();
            start = i;
            continue;
        }
        i += 1;
    }
    out.push(s[start..].trim().to_string());
    out
}

fn unwrap_outer(s: &str) -> &str {
    if !s.starts_with('(') || !s.ends_with(')') {
        return s;
    }
    let mut depth: i32 = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return if i == s.len() - 1 { s[1..i].trim() } else { s };
        }
    }
    s
}

pub fn top_terms(rule: &str) -> Vec<String> {
    let flat: String = rule.split_whitespace().collect::<Vec<&str>>().join(" ").replace("( ", "(").replace(" )", ")");
    let parts: Vec<String> = split_top(&flat, " and ").into_iter().filter(|p| !p.starts_with("has_soul(")).collect();
    match parts.as_slice() {
        [] => Vec::new(),
        [one] => split_top(unwrap_outer(one), " or "),
        many => vec![many.join(" and ")],
    }
}

fn child_ways(w: &str) -> Option<Vec<String>> {
    let inner: Vec<String> = top_terms(logic_rule(w)?);
    match inner.as_slice() {
        [one] => one.strip_prefix("is_child and ").map(|b| split_top(unwrap_outer(b), " or ")),
        _ => None,
    }
}

pub fn helper_ways(helper: &str) -> Option<Vec<String>> {
    let terms: Vec<String> = logic_rule(helper).map(top_terms).filter(|t| !t.is_empty())?;
    if !terms.iter().any(|t| t == ADULT) {
        return Some(terms);
    }
    let mut out: Vec<String> = Vec::new();
    for w in terms {
        for x in child_ways(&w).unwrap_or_else(|| vec![w.clone()]) {
            if !out.contains(&x) {
                out.push(x);
            }
        }
    }
    Some(out)
}

pub fn wider(old: &str, new: &str) -> bool {
    match (helper_ways(old), helper_ways(new)) {
        (Some(a), Some(b)) => a.iter().all(|w| b.contains(w)),
        _ => false,
    }
}

pub const WIDE_NEVER: &[(&str, &str)] = &[
    ("AlwaysRespawn", "comes back after it dies"),
    ("ClimaxOnly", "is made only while the castle collapses, so it may never stand in the room"),
    ("_Egg", "hatches into another body"),
];

pub fn wide_never(gyaml: &str) -> bool {
    never(gyaml) || NEVER_FROM.iter().any(|n| gyaml.starts_with(n)) || WIDE_NEVER.iter().any(|n| gyaml.contains(n.0))
}

pub const OLD_TEXT: &str = include_str!("../../../../data/logic/OLD_can_kill_text_removed_in_job3.json");

pub fn logic_rule(helper: &str) -> Option<&'static str> {
    static H: std::sync::OnceLock<Option<crate::logic_json::Json>> = std::sync::OnceLock::new();
    static O: std::sync::OnceLock<Option<crate::logic_json::Json>> = std::sync::OnceLock::new();
    let old: Option<&'static str> = O.get_or_init(|| crate::logic_json::parse(OLD_TEXT).ok()).as_ref().and_then(|j| j.get(helper)).and_then(|x| x.as_str());
    old.or_else(|| H.get_or_init(|| crate::logic_json::parse(include_str!("../../../../data/logic/LogicHelpers.json")).ok()).as_ref()?.get(helper)?.as_str())
}

pub fn adult_way(helper: &str) -> bool {
    logic_rule(helper).is_some_and(|r| top_terms(r).iter().any(|t| t == ADULT))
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
    fn the_ice_cavern_bans_the_dodongo_and_only_there() {
        assert!(!banned("IceCavern/IceCavern_Level_Room_01_Prefab_38f7", "Enemy_TorchSlug"));
        assert!(!swap::kept("IceCavern_Level_Room_01", "Enemy_TorchSlug"));
        assert!(banned("IceCavern/IceCavern_Level_Room_01_Prefab_38f7", "Enemy_Dodongo"));
        assert!(banned("IceCavern/IceCavern_Level_Room_04_Prefab_2b51", "Enemy_Dodongo"));
        assert!(!banned("IceCavern/IceCavern_Level_Room_01_Prefab_38f7", "Enemy_Dinolfos"));
        assert!(!banned("DodongoCavern/DodongoCavern_Room_01", "Enemy_Dodongo"));
        assert!(swap::kept("IceCavern_Level_Room_01", "Enemy_Dodongo") && !swap::kept("FireTemple", "Enemy_Dodongo"));
    }

    #[test]
    fn every_kind_that_may_be_placed_is_sword_only_or_needs_items_and_has_one_clean_death() {
        let p: Vec<&str> = pool();
        assert!(p.len() >= 12, "{p:?}");
        let gates: Vec<crate::difficulty::gate_data::Gate> = crate::difficulty::gate_data::catalog().unwrap();
        let mut items: Vec<&str> = Vec::new();
        for g in &p {
            let k: &Kill = of(g).unwrap();
            assert!(crate::difficulty::gate_scan::target(g).is_some(), "{g}");
            assert!(!g.contains("AlwaysRespawn") && !NEVER_FROM.iter().any(|n| g.starts_with(n)), "{g}");
            assert!(!never(g) && !["Enemy_Dekubaba", "Enemy_Biri", "Enemy_Poe"].contains(g), "{g}");
            if needs_items(k) {
                let counted: usize = gates.iter().filter(|x| !x.boss && x.mech == crate::difficulty::gate_data::COUNTER).flat_map(|x| x.foes.iter()).filter(|f| f.counted && f.kind == *g).count();
                assert!(counted >= 2, "{g}: the game itself counts it in a kill room only {counted} times");
                assert!(!k.child.contains(&"Kokiri_Sword") && !k.adult.contains(&ADULT), "{g}");
                items.push(g);
                continue;
            }
            assert_eq!(k.child[0], "Kokiri_Sword", "{g}");
            assert_eq!(swap::beat(g), swap::Beat::Blade, "{g}");
            assert!(mini(g) || swap::class(g).is_some(), "{g}");
            assert!(mini(g) || !horde::NEVER.iter().any(|n| g.starts_with(n)), "{g}");
        }
        assert_eq!(items, vec!["Enemy_Beamos"]);
        for m in MINIS {
            assert!(p.contains(m) && horde::kind(m).is_some_and(|k| k.class == horde::Class::Mini), "{m}");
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
        let generated: Vec<String> = crate::difficulty::kill_gen::families(crate::difficulty::enemy_data::data().unwrap()).unwrap().into_keys().collect();
        assert!(generated.iter().all(|g| g.starts_with("can_kill_") && !old.contains(&format!("\"{g}\"")) && KILLS.iter().all(|k| k.helper != g)), "{generated:?}");
        let j: crate::json::Json = crate::json::parse(&helpers()).unwrap();
        assert_eq!(j.get("kill_wolfos").and_then(|x| x.as_str()), Some("is_adult or Kokiri_Sword or Slingshot or can_use(Dins_Fire)"));
        assert_eq!(j.get("kill_beamos").and_then(|x| x.as_str()), Some("(is_adult and (Bombs)) or (is_child and (Bombs))"));
    }

    fn ways(k: &Kill) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = if needs_items(k) { k.adult.to_vec() } else { vec![ADULT] };
        out.extend(k.child.iter().copied().filter(|c| !k.adult.contains(c)));
        out
    }

    #[test]
    fn a_replacement_covers_the_old_kind_only_when_every_way_to_kill_it_still_works() {
        let stinger: &Kill = of("Enemy_Stinger").unwrap();
        assert!(covers(stinger, of("Enemy_Tektite_Red").unwrap()));
        let blue: &Kill = of("Enemy_Tektite_Blue").unwrap();
        assert!(covers(stinger, blue) && covers(blue, stinger) && !covers(of("Enemy_Wolfos").unwrap(), blue) && !pool().contains(&blue.gyaml));
        assert!(!covers(stinger, of("Enemy_Keese").unwrap()));
        assert!(covers(of("Enemy_Keese").unwrap(), of("Enemy_BabyDodongo").unwrap()));
        assert!(!covers(stinger, of("Enemy_Wolfos").unwrap()));
        assert!(covers(stinger, of("Enemy_LikeLike").unwrap()));
        assert!(never("Enemy_Floormaster_Truth") && never("Enemy_Leever_Fixed") && never("Enemy_LikeLike") && !never("Enemy_Wolfos"));
        assert!(KILLS.iter().all(|k| !k.place || !never(k.gyaml)));
        assert!(covers(of("Enemy_TorchSlug").unwrap(), of("Enemy_Dodongo").unwrap()));
        assert!(!covers(of("Enemy_Freezard_Fixed").unwrap(), of("Enemy_Wolfos").unwrap()));
        for g in pool() {
            let k: &Kill = of(g).unwrap();
            assert_eq!(covers(of("Enemy_Stalfos").unwrap(), k), !needs_items(k), "{g}");
        }
        let beamos: &Kill = of("Enemy_Beamos").unwrap();
        assert!(covers(beamos, beamos) && !covers(stinger, beamos) && !covers(of("Enemy_Freezard_Fixed").unwrap(), beamos));
        assert!(covers(beamos, of("Enemy_Tektite_Red").unwrap()) && !covers(beamos, of("Enemy_Wolfos").unwrap()));
        assert!(covers(of("Enemy_Dinolfos").unwrap(), of("Enemy_IronKnuckle_Silver").unwrap()) && !covers(stinger, of("Enemy_Stalfos").unwrap()));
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
            let ways: Vec<&str> = ways(k);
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
            let more: &str = if needs_items(k) && !zero.contains(&"SmallWeapon") { "; the row asks an adult for more than a sword, as the upstream helper does, though the file lets a sword hurt it" } else { "" };
            lines.push(format!("{} ({} file(s)): every listed way hurts it; immune to {:?}{more}", k.gyaml, files.len(), zero));
        }
        println!("{}", lines.join("
"));
        assert_eq!(lines.len(), KILLS.len());
    }

    #[test]
    fn in_a_room_with_no_reviewed_row_on_a_child_map_every_way_upstream_lets_a_child_kill_the_old_kind_kills_the_new_one_in_200_plans() {
        use crate::difficulty::gate_plan;
        let old: crate::logic_json::Json = crate::logic_json::parse(OLD_TEXT).unwrap();
        let ways_of = |k: &Kill| -> Vec<String> { top_terms(old.get(&upstream(k)).and_then(|x| x.as_str()).unwrap()) };
        let gates: Vec<crate::difficulty::gate_data::Gate> = crate::difficulty::gate_data::catalog().unwrap();
        let rules: Vec<crate::difficulty::gate_data::Rule> = crate::difficulty::gate_data::rules().unwrap();
        let mut n: usize = 0;
        for i in 0..200 {
            for c in gate_plan::plan_of(&gates, &rules, &format!("up{i}"), gate_plan::SHARE) {
                if rules.iter().any(|r| r.id == c.gate && r.swap) || !swap::child(&c.map) {
                    continue;
                }
                let (a, b): (Vec<String>, Vec<String>) = (ways_of(of(&c.from).unwrap()), ways_of(of(&c.to).unwrap()));
                for w in &a {
                    let parts: Vec<&str> = w.trim_start_matches('(').trim_end_matches(')').split(" and ").collect();
                    assert!(b.contains(w) || parts.iter().any(|p| b.iter().any(|x| x == p)), "{c:?}: upstream lets {w} kill the old kind but not the new one");
                }
                n += 1;
            }
        }
        println!("{n} changes in child-map rooms with no reviewed row checked against the upstream helpers");
    }

    #[test]
    fn the_lizalfos_row_is_all_only_sword_or_slingshot_never_in_a_timed_room_and_capped_like_the_fit_table() {
        let k: &Kill = of("Enemy_Lizalfos").unwrap();
        assert!(k.place && !needs_items(k) && k.child == ["Kokiri_Sword", "Slingshot"]);
        assert!(ALL_ONLY == ["Enemy_Lizalfos"] && !pool().contains(&k.gyaml) && pool_in(true).contains(&k.gyaml));
        assert!(!blade(k.gyaml), "a Lizalfos takes too long for a timed room");
        assert!(covers(of("Enemy_Stalfos").unwrap(), k) && covers(of("Enemy_Dinolfos").unwrap(), k));
        assert!(!covers(of("Enemy_Wolfos").unwrap(), k) && !covers(of("Enemy_Tektite_Red").unwrap(), k) && !covers(of("Enemy_Keese").unwrap(), k));
        assert!(!NEVER_FROM.contains(&k.gyaml));
        let t: crate::difficulty::swap_fit::Table = crate::difficulty::swap_fit::table().unwrap();
        for (g, n) in CAPS {
            assert_eq!(t.body(g).unwrap().room_cap, Some(*n), "{g}");
            assert_eq!(room_cap(g), Some(*n));
        }
        assert_eq!(room_cap("Enemy_Stalfos"), None);
    }

    #[test]
    fn a_kill_helper_counts_as_sword_only_when_a_sword_row_parallels_it_and_upstream_names_the_sword() {
        let old: crate::logic_json::Json = crate::logic_json::parse(OLD_TEXT).unwrap();
        let yes: Vec<String> = KILLS.iter().map(upstream).filter(|h| blade_helper(h)).collect();
        for h in &yes {
            let rule: &str = old.get(h).and_then(|x| x.as_str()).unwrap();
            assert!(top_terms(rule).iter().any(|t| t == SWORD), "{h}: {rule}");
        }
        for h in ["can_kill_stinger", "can_kill_wolfos", "can_kill_redead", "can_kill_tektite", "can_kill_keese"] {
            assert!(blade_helper(h), "{h}");
        }
        for h in ["can_kill_freezard", "can_kill_beamos", "can_kill_peahat", "can_kill_lizalfos", "can_kill_octorok", "kill_wolfos", ""] {
            assert!(!blade_helper(h), "{h}");
        }
        println!("sword-only helpers: {yes:?}");
    }

    #[test]
    fn no_kill_row_is_broader_than_the_upstream_helper_it_parallels() {
        let old: crate::logic_json::Json = crate::logic_json::parse(OLD_TEXT).unwrap();
        let mut lines: Vec<String> = Vec::new();
        for k in KILLS {
            let up: String = upstream(k);
            let rule: &str = old.get(&up).and_then(|x| x.as_str()).unwrap_or_else(|| panic!("{}: no upstream {up}", k.helper));
            let terms: Vec<String> = top_terms(rule);
            let ways: Vec<&str> = ways(k);
            for w in &ways {
                assert!(terms.iter().any(|t| t == w), "{}: {w} is not one of the ways {up} allows ({terms:?})", k.helper);
            }
            lines.push(format!("{} within {up}", k.helper));
        }
        assert_eq!(top_terms("has_soul(Keese) and (is_adult or Boomerang or (Nuts and Bombs))"), vec!["is_adult", "Boomerang", "(Nuts and Bombs)"]);
        assert!(!top_terms("has_soul(Keese) and (is_adult or (Nuts and Bombs))").contains(&WIDE.to_string()));
        println!("{}", lines.join("
"));
        assert_eq!(lines.len(), KILLS.len());
    }

    #[test]
    fn every_can_kill_helper_splits_into_balanced_ways_that_rebuild_it_and_only_a_bare_is_adult_way_counts_as_adult() {
        let old: crate::logic_json::Json = crate::logic_json::parse(OLD_TEXT).unwrap();
        let no_adult: &[&str] = &["can_kill_armos", "can_kill_octorok", "can_kill_octorok_with_bombs", "can_kill_octorok_with_bombs_or_magic", "can_kill_octorok_with_explosives_or_magic", "can_kill_beamos", "can_kill_beamos_with_bomb_flower", "can_kill_biri", "can_kill_bari", "can_kill_tailsparan", "can_kill_blue_bubble", "can_kill_deku_baba", "can_kill_peahat", "can_kill_flying_peahat", "can_kill_flare_dancer"];
        let mut n: usize = 0;
        for (h, v) in old.as_obj().unwrap().iter().filter(|x| x.0.starts_with("can_kill_")) {
            let rule: &str = v.as_str().unwrap();
            let terms: Vec<String> = top_terms(rule);
            assert!(!terms.is_empty() && terms.iter().all(|t| !t.is_empty()), "{h}: {terms:?}");
            for t in &terms {
                let mut depth: i32 = 0;
                for c in t.chars() {
                    depth += i32::from(c == '(') - i32::from(c == ')');
                    assert!(depth >= 0, "{h}: {t}");
                }
                assert_eq!(depth, 0, "{h}: {t}");
            }
            let flat: String = rule.split_whitespace().collect::<Vec<&str>>().join(" ").replace("( ", "(").replace(" )", ")");
            let body: &str = flat.split_once(") and ").unwrap().1;
            let joined: String = terms.join(" or ");
            assert!(body == joined || body == format!("({joined})"), "{h}: {body} rebuilt as {joined}");
            assert_eq!(adult_way(h), !no_adult.contains(&h.as_str()), "{h}: {terms:?}");
            let w: Vec<String> = helper_ways(h).unwrap();
            assert!(terms.iter().all(|t| w.contains(t) || (adult_way(h) && logic_rule(t).is_some())), "{h}: {w:?}");
            n += 1;
        }
        assert_eq!(top_terms("has_soul(Flare_Dancer) and (Bombs or Hookshot) and (is_adult or Sticks)"), vec!["(Bombs or Hookshot) and (is_adult or Sticks)"]);
        assert_eq!(top_terms("has_soul(Peahat) and is_child and (Sticks or Slingshot)"), vec!["is_child and (Sticks or Slingshot)"]);
        assert_eq!(top_terms("has_soul(Beamos) and Bombs"), vec!["Bombs"]);
        assert_eq!(helper_ways("can_kill_skulltula").unwrap(), ["is_adult", "Slingshot", "Sticks", "Kokiri_Sword", "Bombs", "can_use(Dins_Fire)", "can_use(Megaton_Hammer)"]);
        assert!(wider("can_kill_skulltula", "can_kill_gohma_larva") && !wider("can_kill_gohma_larva", "can_kill_skulltula"));
        assert!(wider("can_kill_skulltula", "can_kill_wallmaster") && !wider("can_kill_wallmaster", "can_kill_skulltula"));
        assert!(!wider("can_kill_skulltula", "can_kill_stalfos") && wider("can_kill_stalfos", "can_kill_wolfos") && !wider("can_kill_wolfos", "can_kill_stalfos"));
        assert!(!wider("can_kill_skulltula", "") && !wider("", "can_kill_wolfos"));
        println!("{n} can_kill helpers parsed");
        assert!(n >= 40, "{n}");
    }
}
