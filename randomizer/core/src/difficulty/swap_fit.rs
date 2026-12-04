use std::collections::BTreeMap;
use std::collections::HashMap as Map;
use std::collections::HashSet as Set;

use crate::difficulty::gate_data;
use crate::difficulty::gate_kills;
use crate::difficulty::horde::{self, Class, Kind};
use crate::difficulty::swap;
use crate::difficulty::swap_why::{self as wy, Why as W};
use crate::error::{Error, Res};
use crate::json::{self, Json};

pub const TABLE: &str = include_str!("../../../../data/enemy_fit.json");
pub const FORMAT: i64 = 1;
pub const BIG: f32 = 1.0;
pub const ROOF: f32 = 8.0;
pub const SLACK: f32 = 0.05;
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

#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub kind: String,
    pub medium: String,
    pub radius: Option<f32>,
    pub height: Option<f32>,
    pub min_radius: f32,
    pub min_width: f32,
    pub min_ceiling: f32,
    pub same_fighter_as: Option<String>,
    pub room_cap: Option<u32>,
    pub map_cap: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub map: String,
    pub hash: u64,
    pub kind: String,
    pub medium: String,
    pub clear: Option<f32>,
    pub width: Option<f32>,
    pub ceiling: Option<f32>,
    pub roof: Option<f32>,
    pub nearest: Option<f32>,
    pub measured: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub bodies: BTreeMap<String, Body>,
    pub spots: Map<(String, u64), Spot>,
    pub kept: Set<(String, u64)>,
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

fn need(j: &Json, key: &str) -> Res<f32> {
    num(j, key).ok_or_else(|| bad(&format!("{key} is missing")))
}

fn cap(j: &Json, key: &str) -> Option<u32> {
    j.get(key).and_then(|x| x.as_i64()).map(|v| v as u32)
}

pub fn from_json(j: &Json) -> Res<Table> {
    if j.get("format").and_then(|x| x.as_i64()) != Some(FORMAT) {
        return Err(bad("the table has another format"));
    }
    let mut t: Table = Table::default();
    for b in j.get("kinds").and_then(|x| x.as_arr()).ok_or_else(|| bad("kinds is missing"))? {
        let kind: String = text(b, "kind")?;
        let fighter: Option<String> = b.get("same_fighter_as").and_then(|x| x.as_str()).map(|s| s.to_string());
        let body: Body = Body { kind: kind.clone(), medium: text(b, "medium")?, radius: num(b, "radius"), height: num(b, "height"), min_radius: need(b, "min_radius")?, min_width: need(b, "min_width")?, min_ceiling: need(b, "min_ceiling")?, same_fighter_as: fighter, room_cap: cap(b, "room_cap"), map_cap: cap(b, "map_cap") };
        t.bodies.insert(kind, body);
    }
    for s in j.get("spots").and_then(|x| x.as_arr()).ok_or_else(|| bad("spots is missing"))? {
        let hash: u64 = u64::from_str_radix(&text(s, "hash")?, 16).map_err(|_| bad("a hash is not hex"))?;
        let map: String = text(s, "map")?;
        let measured: bool = s.get("measured").and_then(|x| x.as_bool()).ok_or_else(|| bad("measured is missing"))?;
        let spot: Spot = Spot { map: map.clone(), hash, kind: text(s, "kind")?, medium: text(s, "medium")?, clear: num(s, "clear"), width: num(s, "width"), ceiling: num(s, "ceiling"), roof: num(s, "roof"), nearest: num(s, "nearest"), measured };
        t.spots.insert((map, hash), spot);
    }
    Ok(t)
}

pub fn table() -> Res<Table> {
    let mut t: Table = from_json(&json::parse(TABLE)?)?;
    for g in gate_data::catalog()?.into_iter().filter(|g| gate_kills::KEPT_ROOMS.iter().any(|(id, _)| *id == g.id)) {
        t.kept.extend(g.foes.iter().map(|f| (g.map.clone(), f.hash)));
    }
    Ok(t)
}

impl Table {
    pub fn body(&self, g: &str) -> Option<&Body> {
        self.bodies.get(crate::difficulty::tektites::plain(g)).or_else(|| self.bodies.get(g)).or_else(|| self.bodies.get(crate::difficulty::knuckles::origin(g)))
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

pub fn medium_ok(kind: &str, spot: &str) -> bool {
    match kind {
        "air" => spot != "underwater",
        "ground" => matches!(spot, "floor" | "air" | "wall" | "hanging" | "sand"),
        "ceiling" => matches!(spot, "hanging" | "floor" | "air"),
        "wall" => spot == "wall",
        "sand" => spot == "sand",
        "water_surface" => matches!(spot, "water" | "water_surface"),
        "water" | "underwater" => matches!(spot, "water" | "underwater"),
        _ => false,
    }
}

pub fn fits(b: &Body, s: &Spot) -> Result<(), W> {
    if !s.measured {
        Err(W::FitUnmeasured)
    } else if b.room_cap == Some(0) || b.map_cap == Some(0) {
        Err(W::FitCap)
    } else if !medium_ok(&b.medium, &s.medium) {
        Err(W::FitMedium)
    } else if s.clear.is_some_and(|c| b.min_radius > c + SLACK) || s.width.is_some_and(|w| b.min_width > w + SLACK) {
        Err(W::FitWide)
    } else if b.medium == "ceiling" && s.roof.is_none_or(|r| r > ROOF) {
        Err(W::FitRoof)
    } else if s.ceiling.is_some_and(|c| b.min_ceiling > c + SLACK) {
        Err(W::FitTall)
    } else if b.min_radius >= BIG && s.nearest.is_some_and(|n| n < 2.0 * b.min_radius) {
        Err(W::FitNeighbour)
    } else {
        Ok(())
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

    #[test]
    fn the_kokiri_forest_passage_takes_a_keese_but_not_a_flare_dancer() {
        let t: Table = table().unwrap();
        for h in BABAS {
            let s: &Spot = t.measured(KF, *h).unwrap();
            assert_eq!(s.kind, "Enemy_Dekubaba_Withered");
            assert!(s.clear.is_some_and(|c| c > 1.3 && c < 1.6), "{:?}", s.clear);
            assert!(s.nearest.is_some_and(|n| (n - 1.71).abs() < 0.02), "{:?}", s.nearest);
            assert_eq!(t.why("Enemy_Keese", s), Ok(()));
            assert_eq!(t.why("Enemy_MiddleBoss_FlareDancer", s), Err(W::FitWide));
            let wide: Body = Body { min_radius: 1.2, min_width: 2.4, ..t.body("Enemy_MiddleBoss_FlareDancer").unwrap().clone() };
            assert_eq!(fits(&wide, s), Err(W::FitNeighbour));
        }
    }

    #[test]
    fn each_reason_fires_on_its_own_measure() {
        let s: Spot = Spot { map: "M".to_string(), hash: 1, kind: "Enemy_Keese".to_string(), medium: "floor".to_string(), clear: Some(3.0), width: Some(6.0), ceiling: Some(4.0), roof: Some(4.0), nearest: None, measured: true };
        let b: Body = Body { kind: "K".to_string(), medium: "ground".to_string(), radius: Some(0.5), height: Some(1.0), min_radius: 1.0, min_width: 2.0, min_ceiling: 2.0, same_fighter_as: None, room_cap: None, map_cap: None };
        assert_eq!(fits(&b, &s), Ok(()));
        assert_eq!(fits(&b, &Spot { measured: false, ..s.clone() }), Err(W::FitUnmeasured));
        assert_eq!(fits(&b, &Spot { medium: "water".to_string(), ..s.clone() }), Err(W::FitMedium));
        assert_eq!(fits(&b, &Spot { width: Some(1.5), ..s.clone() }), Err(W::FitWide));
        assert_eq!(fits(&b, &Spot { ceiling: Some(1.5), ..s.clone() }), Err(W::FitTall));
        assert_eq!(fits(&Body { medium: "ceiling".to_string(), ..b.clone() }, &Spot { roof: None, ..s.clone() }), Err(W::FitRoof));
        assert_eq!(fits(&b, &Spot { nearest: Some(1.5), ..s.clone() }), Err(W::FitNeighbour));
        assert_eq!(fits(&Body { map_cap: Some(0), ..b.clone() }, &s), Err(W::FitCap));
        assert!(capped(&Body { room_cap: Some(1), ..b.clone() }, 1, 1));
        assert!(!capped(&Body { room_cap: Some(2), ..b }, 1, 1));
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
