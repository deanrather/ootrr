use crate::difficulty::enemy_data as ed;
use crate::difficulty::kill_gen;
use crate::difficulty::swap;

pub const MINIS: &[&str] = &["Enemy_Stalfos", "Enemy_Dinolfos", "Enemy_IronKnuckle_Silver"];
pub const NEVER_FROM: &[&str] = &["Enemy_DungeonBoss", "Enemy_DeadHand"];
pub const SAFE_NODE: &str = "ActorLogicSimpleActor";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomKind {
    pub gyaml: &'static str,
    pub place: bool,
}

const fn row(gyaml: &'static str, place: bool) -> RoomKind {
    RoomKind { gyaml, place }
}

pub const ROOM_KINDS: &[RoomKind] = &[
    row("Enemy_Wolfos", true),
    row("Enemy_Wolfos_White", false),
    row("Enemy_ReDead", true),
    row("Enemy_TorchSlug", true),
    row("Enemy_LikeLike", false),
    row("Enemy_Tektite_Red", true),
    row("Enemy_Tektite_Blue", false),
    row("Enemy_Bubble_Green", true),
    row("Enemy_Dodongo", true),
    row("Enemy_BabyDodongo", true),
    row("Enemy_Keese", true),
    row("Enemy_Stinger", false),
    row("Enemy_Stalfos", true),
    row("Enemy_Dinolfos", true),
    row("Enemy_IronKnuckle_Silver", true),
    row("Enemy_Beamos", true),
    row("Enemy_Floormaster", false),
    row("Enemy_Floormaster_Truth", false),
    row("Enemy_Freezard_Fixed", false),
    row("Enemy_Keese_Fire", false),
    row("Enemy_Gibdo", false),
    row("Enemy_Lizalfos", true),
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
    NEVER.iter().any(|n| gyaml.starts_with(n.0)) || swap::not_ready(gyaml).is_some()
}

pub fn of(gyaml: &str) -> Option<&'static RoomKind> {
    ROOM_KINDS.iter().find(|k| k.gyaml == gyaml)
}

pub fn pool() -> Vec<&'static str> {
    pool_in(false)
}

pub fn pool_in(all: bool) -> Vec<&'static str> {
    ROOM_KINDS.iter().filter(|k| k.place && !never(k.gyaml) && (all || !ALL_ONLY.contains(&k.gyaml))).map(|k| k.gyaml).collect()
}

pub fn ways(gyaml: &str) -> Vec<&'static str> {
    let Some(k) = ed::data().ok().and_then(|d| d.kind(gyaml)) else {
        return Vec::new();
    };
    kill_gen::WEAPONS.iter().filter(|w| w.1(&k.dies_by) == Some(true)).map(|w| w.0).collect()
}

pub fn pairs(gyaml: &str) -> Vec<[&'static str; 2]> {
    let Some(k) = ed::data().ok().and_then(|d| d.kind(gyaml)) else {
        return Vec::new();
    };
    kill_gen::pairs(&[k]).iter().map(|p| [kill_gen::WEAPONS[p[0]].0, kill_gen::WEAPONS[p[1]].0]).collect()
}

fn armed(ways: &[&str], pairs: &[[&str; 2]], age: &[&str]) -> bool {
    ways.iter().any(|x| age.contains(x)) || pairs.iter().any(|p| p.iter().all(|x| age.contains(x)))
}

pub fn sword(gyaml: &str) -> bool {
    ed::data().ok().and_then(|d| d.kind(gyaml)).is_some_and(|k| k.dies_by.sword == Some(true))
}

pub const CHILD_WAYS: &[&str] = &["sword", "bomb", "boomerang", "stick", "slingshot", "dins_fire", "shield"];
pub const ADULT_WAYS: &[&str] = &["sword", "bomb", "hammer", "dins_fire", "hookshot", "shield", "bow"];
pub const ADULT_SUFFIX: &str = "_Adult";

pub fn ages_of(map: &str) -> (bool, bool) {
    if map.ends_with(swap::CHILD_SUFFIX) {
        (true, false)
    } else if map.ends_with(ADULT_SUFFIX) {
        (false, true)
    } else {
        (true, true)
    }
}

pub fn every_age_kills(map: &str, gyaml: &str) -> bool {
    let (w, p): (Vec<&str>, Vec<[&str; 2]>) = (ways(gyaml), pairs(gyaml));
    let (child, adult): (bool, bool) = ages_of(map);
    (!child || armed(&w, &p, CHILD_WAYS)) && (!adult || armed(&w, &p, ADULT_WAYS))
}

pub fn covers(old: &str, new: &str) -> bool {
    let (a, b): (Vec<&str>, Vec<&str>) = (ways(old), ways(new));
    let (pa, pb): (Vec<[&str; 2]>, Vec<[&str; 2]>) = (pairs(old), pairs(new));
    (!a.is_empty() || !pa.is_empty()) && a.iter().all(|w| b.contains(w)) && pa.iter().all(|p| p.iter().any(|w| b.contains(w)) || pb.contains(p))
}

pub fn needs_items(k: &RoomKind) -> bool {
    !sword(k.gyaml)
}

pub fn blade(gyaml: &str) -> bool {
    of(gyaml).is_some() && sword(gyaml) && !swap::TIMED_NOT.contains(&gyaml)
}

pub fn mini(gyaml: &str) -> bool {
    MINIS.contains(&gyaml)
}

pub const WIDE_NEVER: &[(&str, &str)] = &[
    ("AlwaysRespawn", "comes back after it dies"),
    ("ClimaxOnly", "is made only while the castle collapses, so it may never stand in the room"),
    ("_Egg", "hatches into another body"),
];

pub fn wide_never(gyaml: &str) -> bool {
    never(gyaml) || NEVER_FROM.iter().any(|n| gyaml.starts_with(n)) || WIDE_NEVER.iter().any(|n| gyaml.contains(n.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::lottery::{find, Doc, Slot};
    use crate::difficulty::{horde, hurt, swap};
    use crate::murmur::murmur3_32;
    use std::collections::BTreeMap as Tree;

    const RATES: &[(&str, &str)] = &[("sword", "SmallWeapon"), ("slingshot", "SlingshotBullet"), ("boomerang", "Boomerang"), ("bomb", "Bomb"), ("dins_fire", "Fire")];

    fn dies(g: &str) -> Vec<&'static str> {
        let k: &ed::Kind = ed::data().unwrap().kind(g).unwrap_or_else(|| panic!("{g}"));
        kill_gen::WEAPONS.iter().filter(|w| w.1(&k.dies_by) == Some(true)).map(|w| w.0).collect()
    }

    #[test]
    fn a_weapon_pair_counts_for_an_age_only_when_that_age_holds_both_and_covers_like_its_two_weapons() {
        const OCTO: &str = "Enemy_MiddleBoss_BigOcto";
        assert_eq!(pairs(OCTO), vec![["sword", "boomerang"]]);
        assert!(ways(OCTO).is_empty() && pairs("Enemy_Wolfos").is_empty());
        assert!(every_age_kills("KokiriForest_Child", OCTO) && !every_age_kills("KokiriForest_Adult", OCTO) && !every_age_kills("ForestTemple", OCTO));
        assert!(covers(OCTO, OCTO) && covers(OCTO, "Enemy_Wolfos") && !covers("Enemy_Wolfos", OCTO) && !covers(OCTO, "Enemy_Beamos"));
        assert!(every_age_kills("ForestTemple", "Enemy_MiddleBoss_Poe_Meg"), "Meg dies by bombs at either age");
    }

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
            let k: &RoomKind = of(g).unwrap();
            assert!(crate::difficulty::gate_scan::target(g).is_some(), "{g}");
            assert!(!g.contains("AlwaysRespawn") && !NEVER_FROM.iter().any(|n| g.starts_with(n)), "{g}");
            assert!(!never(g) && !["Enemy_Dekubaba", "Enemy_Biri", "Enemy_Poe"].contains(g), "{g}");
            if needs_items(k) {
                let counted: usize = gates.iter().filter(|x| !x.boss && x.mech == crate::difficulty::gate_data::COUNTER).flat_map(|x| x.foes.iter()).filter(|f| f.counted && f.kind == *g).count();
                assert!(counted >= 2, "{g}: the game itself counts it in a kill room only {counted} times");
                assert!(!sword(g) && !ways(g).is_empty(), "{g}");
                items.push(g);
                continue;
            }
            assert!(sword(g), "{g}");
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
    fn room_kinds_are_listed_once_and_each_names_a_generated_kill_helper_no_shim_defines() {
        let helpers: &str = include_str!("../../../../data/logic/LogicHelpers.json");
        let shims: &str = include_str!("../../../../data/logic/shims.json");
        let d: &ed::Data = ed::data().unwrap();
        let fams: Tree<String, Vec<&ed::Kind>> = kill_gen::families(d).unwrap();
        for (i, k) in ROOM_KINDS.iter().enumerate() {
            assert!(ROOM_KINDS.iter().skip(i + 1).all(|o| o.gyaml != k.gyaml), "{}", k.gyaml);
            let f: &String = d.kind(k.gyaml).and_then(|x| x.can_kill.as_ref()).unwrap_or_else(|| panic!("{}: no can_kill", k.gyaml));
            assert!(fams.contains_key(f), "{}: {f}", k.gyaml);
            assert_eq!(crate::difficulty::gate_plan::helper_of(k.gyaml).as_ref(), Some(f));
        }
        let made: String = kill_gen::helpers().unwrap();
        for g in fams.keys() {
            let key: String = format!("\"{g}\"");
            assert!(g.starts_with(kill_gen::PREFIX) && made.contains(&key) && !shims.contains(&key), "{g}");
            let upstream: bool = helpers.contains(&key);
            println!("{g}: {}", if upstream { "upstream's own, replaced by the generated one" } else { "generated only" });
        }
    }

    #[test]
    fn a_replacement_covers_the_old_kind_only_when_every_weapon_that_kills_the_old_kind_kills_it() {
        assert!(covers("Enemy_Stinger", "Enemy_Tektite_Red"));
        assert!(covers("Enemy_Stinger", "Enemy_Tektite_Blue") && covers("Enemy_Tektite_Blue", "Enemy_Stinger") && !covers("Enemy_Wolfos", "Enemy_Tektite_Blue") && !pool().contains(&"Enemy_Tektite_Blue"));
        assert!(!covers("Enemy_Stinger", "Enemy_Keese"));
        assert!(covers("Enemy_Keese", "Enemy_BabyDodongo"));
        assert!(!covers("Enemy_Stinger", "Enemy_Wolfos"));
        assert!(covers("Enemy_Stinger", "Enemy_LikeLike"));
        assert!(never("Enemy_Floormaster_Truth") && never("Enemy_Leever_Fixed") && never("Enemy_LikeLike") && !never("Enemy_Wolfos"));
        assert!(ROOM_KINDS.iter().all(|k| !k.place || !never(k.gyaml)));
        assert!(covers("Enemy_TorchSlug", "Enemy_Dodongo"));
        assert!(!covers("Enemy_Freezard_Fixed", "Enemy_Wolfos"));
        assert!(covers("Enemy_Beamos", "Enemy_Beamos") && !covers("Enemy_Stinger", "Enemy_Beamos") && !covers("Enemy_Freezard_Fixed", "Enemy_Beamos"));
        assert!(covers("Enemy_Beamos", "Enemy_Tektite_Red") && !covers("Enemy_Beamos", "Enemy_Wolfos"));
        assert!(!covers("Enemy_Dinolfos", "Enemy_IronKnuckle_Silver") && covers("Enemy_Dinolfos", "Enemy_Wolfos") && !covers("Enemy_Stinger", "Enemy_Stalfos"));
        assert!(!covers("Enemy_NoSuchKind", "Enemy_Wolfos") && !covers("Enemy_Wolfos", "Enemy_NoSuchKind"));
        let mut pairs: usize = 0;
        for o in ROOM_KINDS {
            for n in ROOM_KINDS {
                let (a, b): (Vec<&str>, Vec<&str>) = (dies(o.gyaml), dies(n.gyaml));
                assert_eq!(covers(o.gyaml, n.gyaml), !a.is_empty() && a.iter().all(|w| b.contains(w)), "{} -> {}", o.gyaml, n.gyaml);
                pairs += usize::from(covers(o.gyaml, n.gyaml));
            }
        }
        println!("{pairs} of {} room-kind pairs cover", ROOM_KINDS.len() * ROOM_KINDS.len());
        assert_eq!(crate::difficulty::gate_plan::term_of(&["Enemy_Wolfos", "Enemy_ReDead", "Enemy_Wolfos"]).as_deref(), Some("can_kill_redead and can_kill_wolfos"));
        assert_eq!(crate::difficulty::gate_plan::term_of(&["Enemy_Anubis"]), None);
        assert_eq!(crate::difficulty::gate_plan::term_of(&[]), None);
    }

    #[test]
    fn every_weapon_a_room_kind_dies_by_that_has_a_damage_name_hurts_it_in_the_games_damage_files() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(std::path::Path::new(&root)).unwrap();
        let mut lines: Vec<String> = Vec::new();
        for k in ROOM_KINDS {
            let es: Vec<crate::sarc::Entry> = crate::sarc::parse(&rf.read_zs(&format!("Pack/Actor/{}.pack.zs", k.gyaml)).unwrap()).unwrap();
            let files: Vec<&crate::sarc::Entry> = es.iter().filter(|e| e.name.starts_with("Life/DamageParameters/")).collect();
            assert!(!files.is_empty(), "{}: no damage file in its pack", k.gyaml);
            let named: Vec<(&str, &str)> = RATES.iter().filter(|r| dies(k.gyaml).contains(&r.0)).copied().collect();
            let mut zero: Vec<&str> = Vec::new();
            for f in &files {
                let d: Doc = Doc::open(&f.data).unwrap();
                let top: Vec<(String, Slot)> = d.map(d.root().unwrap()).unwrap();
                let ext: Slot = find(&top, hurt::EXTERNAL).unwrap();
                let rates: Vec<(u32, Slot)> = d.hash(find(&d.map(ext).unwrap(), hurt::RATES).unwrap()).unwrap();
                for (h, s) in &rates {
                    if f32::from_bits(s.val) == 0.0
                        && let Some(n) = RATES.iter().map(|r| r.1).find(|n| murmur3_32(n.as_bytes(), 0) == *h)
                        && !zero.contains(&n)
                    {
                        zero.push(n);
                    }
                }
                for (w, n) in &named {
                    let r: Option<&(u32, Slot)> = rates.iter().find(|e| e.0 == murmur3_32(n.as_bytes(), 0));
                    let v: f32 = r.map(|e| f32::from_bits(e.1.val)).unwrap_or_else(|| panic!("{}: {n} missing in {}", k.gyaml, f.name));
                    assert!(v > 0.0, "{}: dies_by_{w} is true, but {} gives {n} the rate {v}", k.gyaml, f.name);
                }
            }
            zero.sort();
            lines.push(format!("{} ({} file(s)): {} named weapon(s) hurt it; immune to {:?}", k.gyaml, files.len(), named.len(), zero));
        }
        println!("{}", lines.join("\n"));
        assert_eq!(lines.len(), ROOM_KINDS.len());
    }

    #[test]
    fn every_candidate_for_an_unruled_child_map_foe_dies_by_every_weapon_the_old_kind_dies_by() {
        use crate::difficulty::{gate_derive, gate_plan};
        let gates: Vec<crate::difficulty::gate_data::Gate> = crate::difficulty::gate_data::catalog().unwrap();
        let rules: Vec<crate::difficulty::gate_data::Rule> = gate_derive::rules_for(false).unwrap();
        let mut n: usize = 0;
        for all in [false, true] {
            for room in gate_plan::open_at(&gates, &rules, all, false) {
                if room.rule.is_some_and(|r| gate_plan::leavable(room.gate, r) && !gate_derive::blank(r)) || !swap::child(&room.gate.map) {
                    continue;
                }
                for f in room.gate.foes.iter().filter(|f| gate_plan::changeable_at(room.gate, f, all, false)) {
                    let a: Vec<&str> = dies(&f.kind);
                    for k in gate_plan::options_in(&room, f, false, false, all) {
                        let b: Vec<&str> = dies(k.gyaml);
                        for w in &a {
                            assert!(b.contains(w), "{} {}: {w} kills {} but not the candidate {}", room.gate.id, f.hash, f.kind, k.gyaml);
                        }
                        n += 1;
                    }
                }
            }
        }
        println!("{n} candidates for foes in unruled child-map rooms checked against the kinds' booleans");
        assert!(n > 0);
    }

    #[test]
    fn the_lizalfos_row_is_all_only_sword_beaten_never_in_a_timed_room_and_capped_like_the_fit_table() {
        let k: &RoomKind = of("Enemy_Lizalfos").unwrap();
        assert!(k.place && !needs_items(k) && sword(k.gyaml));
        assert!(ALL_ONLY == ["Enemy_Lizalfos"] && !pool().contains(&k.gyaml) && pool_in(true).contains(&k.gyaml));
        assert!(!blade(k.gyaml), "a Lizalfos takes too long for a timed room");
        assert!(covers("Enemy_Stinger", k.gyaml) && covers("Enemy_Dodongo", k.gyaml) && !covers("Enemy_Stalfos", k.gyaml));
        assert!(!covers("Enemy_Wolfos", k.gyaml) && !covers(k.gyaml, "Enemy_Wolfos") && !covers(k.gyaml, "Enemy_Keese"));
        assert!(!NEVER_FROM.contains(&k.gyaml));
        let t: crate::difficulty::swap_fit::Table = crate::difficulty::swap_fit::table().unwrap();
        for (g, n) in CAPS {
            assert_eq!(t.body(g).unwrap().room_cap, Some(*n), "{g}");
            assert_eq!(room_cap(g), Some(*n));
        }
        assert_eq!(room_cap("Enemy_Stalfos"), None);
    }

    #[test]
    fn a_kind_counts_as_sword_beaten_only_when_its_sword_boolean_is_true_and_then_its_kill_helper_names_the_sword() {
        let d: &ed::Data = ed::data().unwrap();
        let fams: Tree<String, Vec<&ed::Kind>> = kill_gen::families(d).unwrap();
        let mut yes: Vec<&str> = Vec::new();
        for k in d.kinds.values() {
            assert_eq!(sword(&k.id), k.dies_by.sword == Some(true), "{}", k.id);
            if let Some(f) = k.can_kill.as_ref().filter(|_| sword(&k.id)) {
                let rule: String = kill_gen::rule(f, &fams[f]).unwrap();
                assert!(rule.contains("has_sword"), "{}: sword-beaten, yet {f} is {rule}", k.id);
            }
            if blade(&k.id) {
                yes.push(k.id.as_str());
            }
        }
        assert!(blade("Enemy_Wolfos") && blade("Enemy_Stalfos") && !blade("Enemy_Beamos") && !blade("Enemy_Lizalfos") && !blade("Enemy_Bari"));
        assert!(sword("Enemy_Skulltula") && !blade("Enemy_Skulltula"), "only a room kind counts for a timed room");
        assert!(!sword("Enemy_Amos") && !sword("Enemy_NoSuchKind"));
        yes.sort();
        println!("room kinds sword-beaten and quick enough for a timed room: {yes:?}");
        assert!(yes.iter().all(|g| of(g).is_some()));
    }
}
