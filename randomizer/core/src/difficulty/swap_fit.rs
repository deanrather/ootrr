use std::collections::BTreeMap;
use std::collections::HashMap as Map;
use std::collections::HashSet as Set;

use crate::difficulty::enemy_data::{self as ed, Anchor, Movement, Space};
use crate::difficulty::gate_data;
use crate::difficulty::gate_kills;
use crate::difficulty::horde::{self, Class, Kind};
use crate::difficulty::swap;
use crate::difficulty::swap_why::{self as wy, Why as W};
use crate::error::{Error, Res};
use crate::json::{self, Json};

pub const TABLE: &str = include_str!("../../../../data/enemy_fit.json");
pub const FORMAT: i64 = 2;
pub const BIG: f32 = 1.0;
pub const UNFIXED: &[&str] = &["Enemy_Tektite_Blue", "Enemy_Amos"];
pub const PROPS: &[&str] = &["Enemy_GhostPicturePerformer", "Enemy_FlockGuayManager"];
pub const BOSS_PARTS: &[&str] = &["Enemy_KotakeKoume"];
pub const HANDS: &[&str] = &["Enemy_DeadHand_Hand"];
pub const EVENT_KINDS: &[&str] = &["Enemy_Poe_Big", "Enemy_Poe_Flat", "Enemy_Poe_Sharp", "Enemy_SkullKid"];

const fn k(gyaml: &'static str, class: Class, lift: f32) -> Kind {
    Kind { gyaml, class, fun: 1, lift, group: 1, away: false }
}

pub const MORE: &[Kind] = &[
    k("Enemy_Beamos", Class::Flat, 0.0),
    k("Enemy_Beamos_For_High_Place", Class::Flat, 0.0),
    k("Enemy_Moblin", Class::Flat, 0.0),
    k("Enemy_Moblin_Club", Class::Flat, 0.0),
    k("Enemy_Lizalfos", Class::Flat, 0.0),
    k("Enemy_IronKnuckle_White", Class::Flat, 0.0),
    k("Enemy_IronKnuckle_Black", Class::Flat, 0.0),
    k("Enemy_Floormaster_Truth", Class::Flat, 0.0),
    k("Enemy_TrickyDoor", Class::Flat, 0.0),
    k("Enemy_TrickyDoor_SpiritTemple", Class::Flat, 0.0),
    k("Enemy_CrazyFloorTile", Class::Gentle, 0.0),
    k("Enemy_ShellBlade", Class::Gentle, 0.0),
    k("Enemy_Freezard", Class::Gentle, 0.0),
    k("Enemy_Freezard_Fixed", Class::Gentle, 0.0),
    k("Enemy_Tailpasaran", Class::Gentle, 0.0),
    k("Enemy_Dekubaba_Withered", Class::Gentle, 0.0),
    k("Enemy_Gohma_Egg", Class::Gentle, 0.0),
    k("Enemy_Spike", Class::Gentle, 0.0),
    k("Enemy_Gibdo", Class::Gentle, 0.0),
    k("Enemy_Stalfos_ForChild", Class::Gentle, 0.0),
    k("Enemy_Peahat_Larva_Independent", Class::Fly, 1.5),
    k("Enemy_Peahat", Class::Fly, 1.5),
    k("Enemy_Peahat_AircraftCarrier", Class::Fly, 1.5),
    k("Enemy_FlyingPot_SpiritTemple", Class::Fly, 1.5),
    k("Enemy_FlyingPot_ShadowTemple", Class::Fly, 1.5),
    k("Enemy_FlyingPot_IceCavern", Class::Fly, 1.5),
    k("Enemy_Bubble_Blue", Class::Fly, 1.5),
    k("Enemy_Bubble_White", Class::Fly, 1.5),
    k("Enemy_Bubble_Green_Big", Class::Fly, 1.5),
    k("Enemy_Poe_Hyrule", Class::Fly, 0.0),
    k("Enemy_Bari", Class::Fly, 1.5),
    k("Enemy_Shabom", Class::Fly, 2.0),
    k("Enemy_Skulltula_Truth", Class::Ceiling, 4.5),
    k("Enemy_Stinger", Class::Water, 0.0),
    k("Enemy_Stinger_UnderWater", Class::Water, 0.0),
];

pub const ROOM_CAPS: &[(&str, u32)] = &[("Enemy_DeadHand", 1), ("Enemy_Lizalfos", 2), ("Enemy_DarkLink_Roam", 1), ("Enemy_MiddleBoss_FlareDancer", 1)];
pub const MAP_CAPS: &[(&str, u32)] = &[("Enemy_DarkLink_Roam", 1), ("Enemy_MiddleBoss_FlareDancer", 1)];
pub const NEVER: &[&str] = &["Enemy_MiddleBoss_IronKnuckle_Nabooru", "Enemy_MiddleBoss_Poe_Meg", "Enemy_Poe_Amy", "Enemy_Poe_Beth", "Enemy_Poe_Joelle", "Enemy_Poe_SistersBase"];

#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub kind: String,
    pub anchors: Vec<Anchor>,
    pub needs: Option<Space>,
    pub enters_voids: Option<bool>,
    pub enters_water: Option<bool>,
    pub moves: Option<Movement>,
    pub room_cap: Option<u32>,
    pub map_cap: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub map: String,
    pub hash: u64,
    pub kind: String,
    pub nearest: Option<f32>,
    pub at: Option<ed::Spot>,
    pub measured: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub bodies: BTreeMap<String, Body>,
    pub spots: Map<(String, u64), Spot>,
    pub kept: Set<(String, u64)>,
}

fn capped_at(caps: &[(&str, u32)], g: &str) -> Option<u32> {
    if NEVER.contains(&g) { Some(0) } else { caps.iter().find(|(k, _)| *k == g).map(|(_, n)| *n) }
}

pub fn body_of(k: &ed::Kind) -> Body {
    Body { kind: k.id.clone(), anchors: k.anchors.clone(), needs: k.needs, enters_voids: k.enters_voids, enters_water: k.enters_water, moves: k.movement, room_cap: capped_at(ROOM_CAPS, &k.id), map_cap: capped_at(MAP_CAPS, &k.id) }
}

fn bad(what: &str) -> Error {
    Error::Msg(format!("enemy fit: {what}"))
}

fn text(j: &Json, key: &str) -> Res<String> {
    j.get(key).and_then(|x| x.as_str()).map(|s| s.to_string()).ok_or_else(|| bad(&format!("{key} is missing")))
}

fn num(j: &Json, key: &str) -> Option<f32> {
    j.get(key).and_then(|x| x.as_f64()).map(|v| v as f32)
}

pub fn from_json(j: &Json, d: &ed::Data) -> Res<Table> {
    if j.get("format").and_then(|x| x.as_i64()) != Some(FORMAT) {
        return Err(bad("the table has another format"));
    }
    let mut t: Table = Table::default();
    for k in d.kinds.values() {
        t.bodies.insert(k.id.clone(), body_of(k));
    }
    for s in j.get("spots").and_then(|x| x.as_arr()).ok_or_else(|| bad("spots is missing"))? {
        let hash: u64 = u64::from_str_radix(&text(s, "hash")?, 16).map_err(|_| bad("a hash is not hex"))?;
        let map: String = text(s, "map")?;
        let at: Option<ed::Spot> = d.by_hash(hash).and_then(|p| p.spot.clone());
        let spot: Spot = Spot { map: map.clone(), hash, kind: text(s, "kind")?, nearest: num(s, "nearest"), measured: at.is_some(), at };
        t.spots.insert((map, hash), spot);
    }
    Ok(t)
}

pub fn table() -> Res<Table> {
    let mut t: Table = from_json(&json::parse(TABLE)?, ed::data()?)?;
    for g in gate_data::catalog()?.into_iter().filter(|g| gate_kills::KEPT_ROOMS.iter().any(|(id, _)| *id == g.id)) {
        t.kept.extend(g.foes.iter().map(|f| (g.map.clone(), f.hash)));
    }
    Ok(t)
}

impl Table {
    pub fn body(&self, g: &str) -> Option<&Body> {
        self.bodies.get(g).or_else(|| self.bodies.get(crate::difficulty::tektites::plain(g))).or_else(|| self.bodies.get(crate::difficulty::copies::origin(g)))
    }

    pub fn kept_room(&self, map: &str, h: u64) -> bool {
        self.kept.contains(&(map.to_string(), h))
    }

    pub fn spot(&self, map: &str, h: u64) -> Option<&Spot> {
        self.spots.get(&(map.to_string(), h))
    }

    pub fn measured(&self, map: &str, h: u64) -> Option<&Spot> {
        self.spot(map, h).filter(|s| s.measured)
    }

    pub fn why(&self, g: &str, s: &Spot) -> Result<(), W> {
        match self.body(g) {
            Some(b) => fits(b, s),
            None => Err(W::FitNoSize),
        }
    }
}

pub fn made(map: &str, hash: u64, kind: &str, offers: &[(Anchor, f64, f64)]) -> Spot {
    let o: Vec<ed::Offer> = offers.iter().map(|(a, c, h)| ed::Offer { anchor: *a, space: Space { clear_radius: Some(*c), headroom: Some(*h) } }).collect();
    let at: ed::Spot = ed::Spot { offers: o, floor_drop: None, water_depth: None, nearest_open: None, has_voids: None, offers_from: "region".to_string(), water_near: None };
    Spot { map: map.to_string(), hash, kind: kind.to_string(), nearest: None, at: Some(at), measured: true }
}

pub fn radius(b: &Body) -> f32 {
    b.needs.and_then(|n| n.clear_radius).unwrap_or(0.0) as f32
}

pub fn fits(b: &Body, s: &Spot) -> Result<(), W> {
    if !s.measured {
        Err(W::FitUnmeasured)
    } else if b.room_cap == Some(0) || b.map_cap == Some(0) {
        Err(W::FitCap)
    } else {
        ed::why_at(&b.anchors, b.needs.as_ref(), b.enters_voids, b.enters_water, b.moves, s.at.as_ref(), 1.0)?;
        if radius(b) >= BIG && s.nearest.is_some_and(|n| n < 2.0 * radius(b)) { Err(W::FitNeighbour) } else { Ok(()) }
    }
}

pub fn capped(b: &Body, room: u32, map: u32) -> bool {
    b.room_cap.is_some_and(|c| room >= c) || b.map_cap.is_some_and(|c| map >= c)
}

pub fn more(g: &str) -> Option<&'static Kind> {
    MORE.iter().find(|k| k.gyaml == g)
}

pub fn out_why(g: &str) -> W {
    if PROPS.iter().any(|p| g.starts_with(p)) {
        W::Prop
    } else if BOSS_PARTS.iter().any(|p| g.starts_with(p)) {
        W::Boss
    } else if HANDS.contains(&g) {
        W::Hand
    } else if EVENT_KINDS.contains(&g) {
        W::EventKind
    } else {
        wy::kind(g)
    }
}

pub fn sourced(g: &str) -> Result<&'static Kind, W> {
    match swap::sourced(g) {
        Err(W::Fixed) if UNFIXED.iter().any(|u| horde::kind(g).is_some_and(|k| k.gyaml == *u)) => horde::kind(g).ok_or(W::Fixed),
        Err(W::NotSource) => more(g).ok_or_else(|| out_why(g)),
        r => r,
    }
}

pub fn source(g: &str) -> Result<&'static Kind, W> {
    sourced(g).or_else(|w| crate::difficulty::swap_skull::wall(g).ok_or(w))
}

pub fn target(g: &str) -> Result<&'static Kind, W> {
    match swap::sourced(g) {
        Err(W::Fixed) if UNFIXED.iter().any(|u| horde::kind(g).is_some_and(|k| k.gyaml == *u)) => horde::kind(g).ok_or(W::Fixed),
        r => crate::difficulty::swap_any::target_why(g, true).or(r),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KF: &str = "KokiriForest_Child";
    const BABAS: &[u64] = &[0x2aef_f97e_e0b5_388c, 0xfc29_187a_e9e8_945e];

    #[test]
    fn the_shipped_table_parses_and_names_every_pool_kind() {
        let t: Table = table().unwrap();
        assert!(t.bodies.len() > 100, "{}", t.bodies.len());
        assert!(t.spots.len() > 1000, "{}", t.spots.len());
        for k in horde::KINDS.iter().chain(MORE.iter()) {
            assert!(t.body(k.gyaml).is_some(), "{} has no size row", k.gyaml);
        }
        let unmeasured: usize = t.spots.values().filter(|s| !s.measured).count();
        let fire: Vec<&Spot> = t.spots.values().filter(|s| s.map == "FireTemple").collect();
        assert!(fire.len() > 50 && fire.iter().filter(|s| !s.measured).count() < 5, "{}", fire.len());
        assert!(unmeasured < 10, "{unmeasured}");
        assert!(t.kept.iter().any(|(m, _)| m == "SpiritTemple"), "the Armos step-switch room is not kept");
    }

    fn at(t: &Table, h: u64) -> &Spot {
        t.spots.values().find(|s| s.hash == h && s.measured).unwrap()
    }

    fn spot_of(anchor: Anchor, clear: f64, head: f64, voids: Option<bool>) -> Spot {
        let mut s: Spot = made("M", 1, "Enemy_Keese", &[(anchor, clear, head)]);
        if let Some(a) = s.at.as_mut() {
            a.has_voids = voids;
        }
        s
    }

    #[test]
    fn the_kokiri_forest_passage_takes_a_keese_and_no_big_kind_beside_its_neighbour() {
        let t: Table = table().unwrap();
        for h in BABAS {
            let s: &Spot = t.measured(KF, *h).unwrap();
            assert_eq!(s.kind, "Enemy_Dekubaba_Withered");
            assert!(s.nearest.is_some_and(|n| (n - 1.71).abs() < 0.02), "{:?}", s.nearest);
            assert_eq!(t.why("Enemy_Keese", s), Ok(()));
            let wide: Body = Body { needs: Some(Space { clear_radius: Some(1.2), headroom: Some(1.0) }), ..t.body("Enemy_Stalfos").unwrap().clone() };
            assert_eq!(fits(&wide, s), Err(W::FitNeighbour));
        }
    }

    #[test]
    fn each_reason_fires_on_its_own_measure() {
        let s: Spot = spot_of(Anchor::Floor, 3.0, 4.0, Some(true));
        let n: Space = Space { clear_radius: Some(1.0), headroom: Some(2.0) };
        let b: Body = Body { kind: "K".to_string(), anchors: vec![Anchor::Floor], needs: Some(n), enters_voids: None, enters_water: None, moves: None, room_cap: None, map_cap: None };
        assert_eq!(fits(&b, &s), Ok(()));
        assert_eq!(fits(&b, &Spot { measured: false, ..s.clone() }), Err(W::FitUnmeasured));
        assert_eq!(fits(&b, &spot_of(Anchor::WaterSurface, 3.0, 4.0, None)), Err(W::FitMedium));
        assert_eq!(fits(&b, &spot_of(Anchor::Floor, 0.9, 4.0, None)), Err(W::FitWide));
        assert_eq!(fits(&b, &spot_of(Anchor::Floor, 3.0, 1.5, None)), Err(W::FitTall));
        assert_eq!(fits(&Body { anchors: vec![Anchor::Ceiling], ..b.clone() }, &s), Err(W::FitRoof));
        assert_eq!(fits(&Body { enters_voids: Some(true), ..b.clone() }, &s), Err(W::FitVoid));
        assert_eq!(fits(&Body { enters_voids: Some(false), ..b.clone() }, &s), Ok(()));
        assert_eq!(fits(&Body { enters_voids: Some(true), ..b.clone() }, &spot_of(Anchor::Floor, 3.0, 4.0, Some(false))), Ok(()));
        assert_eq!(fits(&b, &Spot { nearest: Some(1.5), ..s.clone() }), Err(W::FitNeighbour));
        assert_eq!(fits(&Body { map_cap: Some(0), ..b.clone() }, &s), Err(W::FitCap));
        assert_eq!(fits(&Body { needs: None, ..b.clone() }, &s), Err(W::FitNoSize));
        assert!(capped(&Body { room_cap: Some(1), ..b.clone() }, 1, 1));
        assert!(!capped(&Body { room_cap: Some(2), ..b }, 1, 1));
    }

    #[test]
    fn every_caller_reads_one_rule_the_kinds_needs_against_the_placements_offers() {
        let t: Table = table().unwrap();
        let d: &ed::Data = ed::data().unwrap();
        let (mut fit, mut seen): (usize, usize) = (0, 0);
        for s in t.spots.values().filter(|s| s.measured) {
            let p: &ed::Placement = d.by_hash(s.hash).unwrap();
            for k in d.placeable() {
                let w: Result<(), W> = t.why(&k.id, s);
                let room: bool = matches!(w, Ok(()) | Err(W::FitNeighbour) | Err(W::FitCap));
                assert_eq!(room, ed::fits(k, p), "{} {:x} {}: the table says {w:?}", s.map, s.hash, k.id);
                seen += 1;
                fit += usize::from(room);
            }
        }
        println!("{fit} of {seen} (spot, placeable kind) pairs fit, the same from the table and from the kinds data");
        assert!(seen > 10_000, "{seen}");
    }

    #[test]
    fn a_moblin_is_refused_at_a_keese_wall_spot_that_takes_a_keese() {
        let t: Table = table().unwrap();
        let s: &Spot = at(&t, 0xfba2_f9f8_4565_c8cf);
        assert_eq!((s.map.as_str(), s.kind.as_str()), ("BottomOfTheWell", "Enemy_Keese"));
        assert_eq!(t.why("Enemy_Keese", s), Ok(()));
        assert_eq!(t.why("Enemy_Moblin", s), Err(W::FitWide));
    }

    #[test]
    fn a_water_spot_refuses_a_floor_kind_and_an_octorok_is_refused_on_dry_floor() {
        let t: Table = table().unwrap();
        let wet: &Spot = at(&t, 0xc73a_c5f6_8e7b_ec54);
        assert_eq!(wet.kind, "Enemy_Octorok");
        assert_eq!(wet.at.as_ref().map(|a| a.offers_from.as_str()), Some("region, water from the kind"));
        assert_eq!(t.why("Enemy_Octorok", wet), Ok(()));
        assert_eq!(t.why("Enemy_Stalfos", wet), Err(W::FitMedium));
        let dry: &Spot = at(&t, 0x616f_c451_aa07_73c2);
        assert_eq!(dry.kind, "Enemy_Stalfos");
        assert_eq!(t.why("Enemy_Stalfos", dry), Ok(()));
        assert_eq!(t.why("Enemy_Octorok", dry), Err(W::FitMedium));
    }

    #[test]
    fn dark_link_is_refused_beside_the_shadow_temple_void_and_a_stalfos_is_not() {
        let t: Table = table().unwrap();
        let s: &Spot = at(&t, 0x44eb_7a95_1481_2292);
        assert_eq!((s.map.as_str(), s.kind.as_str()), ("ShadowTemple", "Enemy_Beamos"));
        assert_eq!(s.at.as_ref().and_then(|a| a.has_voids), Some(true));
        assert_eq!(t.body("Enemy_DarkLink_Roam").and_then(|b| b.enters_voids), Some(true));
        assert_eq!(t.why("Enemy_DarkLink_Roam", s), Err(W::FitVoid));
        assert_eq!(t.why("Enemy_Stalfos", s), Ok(()));
    }

    #[test]
    fn a_rooted_kind_is_refused_at_the_hyrule_field_guay_spot_in_the_air_and_the_kinds_seen_landing_are_not() {
        let t: Table = table().unwrap();
        let s: &Spot = at(&t, 0x9e5c_61dc_d64f_5e7c);
        assert_eq!((s.map.as_str(), s.kind.as_str()), ("HyruleField_Adult", "Enemy_Guay_Fixed"));
        assert!(s.at.as_ref().and_then(|a| a.floor_drop).is_some_and(|d| d > ed::AIR_DROP));
        for g in ["Enemy_Dekubaba_Withered", "Enemy_Dekubaba", "Enemy_Tailpasaran", "Enemy_Beamos"] {
            assert_eq!(t.why(g, s), Err(W::FitAir), "{g}");
        }
        for g in ["Enemy_IronKnuckle_Silver_Awake", "Enemy_Wolfos", "Enemy_Stalfos", "Enemy_Gerudo_Fighter", "Enemy_Biri", "Enemy_Keese"] {
            assert_ne!(t.why(g, s), Err(W::FitAir), "{g}");
        }
    }

    #[test]
    fn the_stalfos_seen_underwater_and_dark_link_seen_stuck_in_the_river_are_refused_at_their_spots() {
        let t: Table = table().unwrap();
        let gtg: &Spot = at(&t, 0xc5a6_83a0_8b56_c83b);
        let river: &Spot = at(&t, 0x06c4_0741_975c_f86f);
        assert_eq!((gtg.map.as_str(), gtg.kind.as_str(), river.kind.as_str()), ("GerudoTrainingGround", "Enemy_ShellBlade", "Enemy_Tektite_Blue"));
        let mut dry: Spot = made("M", 1, "Enemy_Stalfos", &[(Anchor::Floor, 5.0, 20.0)]);
        if let Some(a) = dry.at.as_mut() {
            a.water_near = Some(true);
        }
        let got: Vec<(&str, Result<(), W>, bool)> = vec![
            ("weak Stalfos, Gerudo Training Ground Shell Blade spot", t.why("Enemy_Stalfos_Weak", gtg), t.why("Enemy_Stalfos_Weak", gtg) == Err(W::FitMedium)),
            ("Shell Blade, its own spot", t.why("Enemy_ShellBlade", gtg), t.why("Enemy_ShellBlade", gtg) != Err(W::FitMedium)),
            ("Dark Link, Hyrule Field Blue Tektite spot", t.why("Enemy_DarkLink_Roam", river), t.why("Enemy_DarkLink_Roam", river).is_err()),
            ("Blue Tektite, its own spot", t.why("Enemy_Tektite_Blue", river), t.why("Enemy_Tektite_Blue", river).is_ok()),
            ("Dark Link, dry floor near water", t.why("Enemy_DarkLink_Roam", &dry), t.why("Enemy_DarkLink_Roam", &dry) == Err(W::FitWater)),
            ("Stalfos, dry floor near water", t.why("Enemy_Stalfos", &dry), t.why("Enemy_Stalfos", &dry).is_ok()),
        ];
        for g in &got {
            println!("WATER {}: {:?} {}", g.0, g.1, if g.2 { "as wanted" } else { "WRONG" });
        }
        assert!(got.iter().all(|g| g.2), "{got:#?}");
    }

    #[test]
    fn the_leever_seen_sitting_at_the_spirit_temple_armos_spot_is_refused_there_and_stands_only_on_sand() {
        let t: Table = table().unwrap();
        let s: &Spot = at(&t, 0x90c8_268c_8dd5_2212);
        assert_eq!((s.map.as_str(), s.kind.as_str()), ("SpiritTemple", "Enemy_Amos"));
        assert_eq!(t.why("Enemy_Leever_Gate", s), Err(W::FitMedium));
        let fit: Vec<&Spot> = t.spots.values().filter(|s| s.measured && t.why("Enemy_Leever_Gate", s).is_ok()).collect();
        println!("LEEVER GATE fits {} measured spots: {:?}", fit.len(), fit.iter().map(|s| format!("{} {}", s.map, s.kind)).collect::<Vec<String>>());
        assert!(!fit.is_empty());
        assert!(fit.iter().all(|s| s.at.as_ref().is_some_and(|a| ed::offered(a).iter().any(|o| o.anchor == Anchor::Sand))));
    }

    #[test]
    fn only_real_reasons_keep_a_kind_from_being_replaced() {
        assert!(sourced("Enemy_Tektite_Blue").is_ok());
        assert!(sourced("Enemy_Amos").is_ok());
        assert!(sourced("Enemy_ShellBlade").is_ok());
        assert_eq!(sourced("Enemy_Poe_Big"), Err(W::EventKind));
        assert_eq!(sourced("Enemy_GhostPicturePerformer_Poe_Meg"), Err(W::Prop));
        assert_eq!(sourced("Enemy_DeadHand_Hand"), Err(W::Hand));
        assert_eq!(sourced("Enemy_DungeonBoss_Goma"), Err(W::Boss));
        assert_eq!(sourced("Enemy_Skulltula_Gold"), Err(W::GoldSkulltula));
        assert!(target("Enemy_Tektite_Blue").is_ok());
        assert!(target("Enemy_Beamos").is_ok());
        assert!(target("Enemy_ShellBlade").is_err());
    }

    #[test]
    fn every_all_kinds_swap_of_two_seeds_fits_its_spot() {
        let Some(root) = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from).filter(|p| p.is_dir()) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let t: Table = table().unwrap();
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&root).unwrap();
        let none = |_p: &str| -> Option<Vec<u8>> { None };
        let (mut seen, mut old, mut plan, mut plan_bad): (usize, usize, usize, usize) = (0, 0, 0, 0);
        for seed in ["fit-0", "fit-1"] {
            let all: Vec<(crate::staging::Out, Vec<swap::Swap>)> = swap::made_as(&mut rf, &none, seed, swap::Mode::All.share(), swap::Mode::All).unwrap();
            for w in all.iter().flat_map(|x| x.1.iter()) {
                let to: &str = crate::difficulty::tektites::plain(&w.to);
                match t.measured(&w.map, w.hash) {
                    Some(s) => {
                        assert_eq!(t.why(to, s), Ok(()), "{seed}: {} {:x} {} -> {to}", w.map, w.hash, w.from);
                        seen += 1;
                    }
                    None => old += 1,
                }
            }
            for g in crate::difficulty::gate_plan::plan_for(seed, swap::Mode::All).unwrap() {
                plan += 1;
                if t.measured(&g.map, g.hash).is_some_and(|s| t.why(crate::difficulty::tektites::plain(&g.to), s).is_err()) {
                    plan_bad += 1;
                }
            }
        }
        eprintln!("{seen} swaps fit their measured spot, {old} on unmeasured spots kept the class rules; kill-room plan: {plan} swaps, {plan_bad} outside the fit table's rules");
        assert!(seen > 300, "{seen}");
        assert_eq!(plan_bad, 0);
    }
}
