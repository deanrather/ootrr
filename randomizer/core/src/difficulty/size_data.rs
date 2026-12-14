use std::collections::BTreeMap as Map;
use std::sync::OnceLock;

use crate::difficulty::stats::SCRIPTED_LIFE;
use crate::enemy_rando::data as rd;
use crate::error::{Error as E, Res};
use crate::json::{self as js, Json as J};

pub const SIZES: &str = include_str!("../../../../data/enemy_sizes.json");
pub const PREFIX: &str = "Enemy_";
pub const CUSTOM: &str = "C_";
pub const MIN_INTERVAL: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Xs,
    S,
    M,
    L,
    Xl,
}

impl Tier {
    pub const ALL: [Tier; 5] = [Tier::Xs, Tier::S, Tier::M, Tier::L, Tier::Xl];

    pub fn label(self) -> &'static str {
        match self {
            Tier::Xs => "XS",
            Tier::S => "S",
            Tier::M => "M",
            Tier::L => "L",
            Tier::Xl => "XL",
        }
    }

    pub fn parse(s: &str) -> Option<Tier> {
        Tier::ALL.into_iter().find(|t| t.label() == s)
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Overrides {
    pub color_frame: Option<f32>,
    pub hp: Option<i32>,
    pub damage: Option<i32>,
    pub pins: Vec<(String, J)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SizeSpec {
    pub actor: String,
    pub scale: f64,
    pub hp_mult: f64,
    pub damage_mult: f64,
    pub speed_mult: f64,
    pub turn_speed_mult: f64,
    pub attack_interval_mult: f64,
    pub sight_mult: f64,
    pub hand_tuned: bool,
    pub overrides: Overrides,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct SizeTable {
    pub version: i64,
    pub weights: Map<Tier, u32>,
    pub kinds: Map<String, Map<Tier, SizeSpec>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Globals {
    pub hp: f64,
    pub damage: f64,
    pub speed: f64,
}

impl Globals {
    pub const ONE: Globals = Globals { hp: 1.0, damage: 1.0, speed: 1.0 };
}

fn num(j: &J, at: &str, k: &str) -> Res<f64> {
    let v: f64 = j.get(k).and_then(J::as_f64).ok_or_else(|| E::Msg(format!("enemy sizes: {at} has no number {k}")))?;
    if !v.is_finite() || v <= 0.0 {
        return Err(E::Msg(format!("enemy sizes: {at} {k} is {v}, it must be above 0")));
    }
    Ok(v)
}

fn opt_int(j: &J, at: &str, k: &str) -> Res<Option<i32>> {
    match j.get(k) {
        None | Some(J::Null) => Ok(None),
        Some(v) => {
            let n: i64 = v.as_i64().ok_or_else(|| E::Msg(format!("enemy sizes: {at} {k} is not a whole number")))?;
            let i: i32 = i32::try_from(n).map_err(|_| E::Msg(format!("enemy sizes: {at} {k} is out of range")))?;
            if i < 1 {
                return Err(E::Msg(format!("enemy sizes: {at} {k} is {i}, it must be at least 1")));
            }
            Ok(Some(i))
        }
    }
}

fn overrides(j: &J, at: &str) -> Res<Overrides> {
    let o: &J = j.get("overrides").ok_or_else(|| E::Msg(format!("enemy sizes: {at} has no overrides")))?;
    let color_frame: Option<f32> = match o.get("color_frame") {
        None | Some(J::Null) => None,
        Some(v) => Some(v.as_f64().ok_or_else(|| E::Msg(format!("enemy sizes: {at} color_frame is not a number")))? as f32),
    };
    let pins: Vec<(String, J)> = match o.get("pins") {
        None | Some(J::Null) => Vec::new(),
        Some(v) => v.as_obj().ok_or_else(|| E::Msg(format!("enemy sizes: {at} pins is not an object")))?.to_vec(),
    };
    Ok(Overrides { color_frame, hp: opt_int(o, at, "hp")?, damage: opt_int(o, at, "damage")?, pins })
}

fn spec(j: &J, kind: &str, tier: Tier) -> Res<SizeSpec> {
    let at: String = format!("{kind} {}", tier.label());
    let actor: String = j.get("actor").and_then(J::as_str).ok_or_else(|| E::Msg(format!("enemy sizes: {at} has no actor")))?.to_string();
    let want: String = sized_actor_name(kind, tier);
    if actor != want {
        return Err(E::Msg(format!("enemy sizes: {at} names {actor}, the copy must be named {want}")));
    }
    Ok(SizeSpec {
        actor,
        scale: num(j, &at, "scale")?,
        hp_mult: num(j, &at, "hp_mult")?,
        damage_mult: num(j, &at, "damage_mult")?,
        speed_mult: num(j, &at, "speed_mult")?,
        turn_speed_mult: num(j, &at, "turn_speed_mult")?,
        attack_interval_mult: num(j, &at, "attack_interval_mult")?,
        sight_mult: num(j, &at, "sight_mult")?,
        hand_tuned: j.get("hand_tuned").and_then(J::as_bool).unwrap_or(false),
        overrides: overrides(j, &at)?,
    })
}

impl SizeTable {
    pub fn parse(text: &str) -> Res<SizeTable> {
        let j: J = js::parse(text).map_err(|e| E::Msg(format!("enemy sizes: {e}")))?;
        let version: i64 = j.get("version").and_then(J::as_i64).ok_or(E::Format("enemy sizes: no version"))?;
        if version != 1 {
            return Err(E::Msg(format!("enemy sizes: version {version} is not known")));
        }
        let w: &[(String, J)] = j.get("weights").and_then(J::as_obj).ok_or(E::Format("enemy sizes: no weights"))?;
        let mut weights: Map<Tier, u32> = Map::new();
        for (k, v) in w {
            let t: Tier = Tier::parse(k).ok_or_else(|| E::Msg(format!("enemy sizes: weight {k} is not a size")))?;
            let n: u32 = v.as_i64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| E::Msg(format!("enemy sizes: weight {k} is not a whole number")))?;
            weights.insert(t, n);
        }
        if weights.len() != Tier::ALL.len() {
            return Err(E::Format("enemy sizes: weights must name all five sizes"));
        }
        let ks: &[(String, J)] = j.get("kinds").and_then(J::as_obj).ok_or(E::Format("enemy sizes: no kinds"))?;
        let mut kinds: Map<String, Map<Tier, SizeSpec>> = Map::new();
        let mut actors: Map<String, String> = Map::new();
        for (kind, tiers) in ks {
            let mut by: Map<Tier, SizeSpec> = Map::new();
            for (label, e) in tiers.as_obj().ok_or_else(|| E::Msg(format!("enemy sizes: {kind} is not an object")))? {
                let t: Tier = Tier::parse(label).ok_or_else(|| E::Msg(format!("enemy sizes: {kind} size {label} is not a size")))?;
                if t == Tier::M {
                    return Err(E::Msg(format!("enemy sizes: {kind} lists M, the base kind is M")));
                }
                let s: SizeSpec = spec(e, kind, t)?;
                if let Some(other) = actors.insert(s.actor.clone(), kind.clone()) {
                    return Err(E::Msg(format!("enemy sizes: {} is named by both {other} and {kind}", s.actor)));
                }
                by.insert(t, s);
            }
            kinds.insert(kind.clone(), by);
        }
        Ok(SizeTable { version, weights, kinds })
    }

    pub fn spec(&self, kind: &str, tier: Tier) -> Option<&SizeSpec> {
        self.kinds.get(kind).and_then(|m| m.get(&tier))
    }

    pub fn keep(mut self, placeable: &dyn Fn(&str) -> bool) -> (SizeTable, Vec<String>) {
        let gone: Vec<String> = self.kinds.keys().filter(|k| !placeable(k)).cloned().collect();
        self.kinds.retain(|k, _| placeable(k));
        (self, gone)
    }

    pub fn pairs(&self) -> Vec<(&str, Tier, &SizeSpec)> {
        self.kinds.iter().flat_map(|(k, m)| m.iter().map(move |(t, s)| (k.as_str(), *t, s))).collect()
    }
}

pub fn table() -> Res<&'static SizeTable> {
    static T: OnceLock<Result<SizeTable, String>> = OnceLock::new();
    let r: &Result<SizeTable, String> = T.get_or_init(|| {
        let all: SizeTable = SizeTable::parse(SIZES).map_err(|e| e.to_string())?;
        let d: &rd::Data = rd::data().map_err(|e| e.to_string())?;
        Ok(all.keep(&|k: &str| d.can_be_randomly_placed(k)).0)
    });
    r.as_ref().map_err(|m| E::Msg(m.clone()))
}

pub fn stem_of(base: &str) -> &str {
    let s: &str = base.strip_prefix(PREFIX).unwrap_or(base);
    s.strip_prefix(CUSTOM).unwrap_or(s)
}

pub fn sized_actor_name(base: &str, tier: Tier) -> String {
    format!("{PREFIX}{CUSTOM}{}_{}", tier.label(), stem_of(base))
}

pub fn tier_of(actor: &str) -> Option<(Tier, &str)> {
    let rest: &str = actor.strip_prefix(PREFIX)?.strip_prefix(CUSTOM)?;
    let (label, stem): (&str, &str) = rest.split_once('_')?;
    let t: Tier = Tier::parse(label)?;
    if t == Tier::M || stem.is_empty() {
        return None;
    }
    Some((t, stem))
}

pub fn base_kind_of<'a>(actor: &str, table: &'a SizeTable) -> Option<&'a str> {
    let (t, stem): (Tier, &str) = tier_of(actor)?;
    table.kinds.iter().find(|(k, m)| stem_of(k) == stem && m.get(&t).is_some_and(|s| s.actor == actor)).map(|(k, _)| k.as_str())
}

pub fn max_life(base: i32, s: &SizeSpec, g: &Globals) -> i32 {
    if let Some(h) = s.overrides.hp {
        return h;
    }
    if base <= 0 {
        return base;
    }
    let n: f64 = (base as f64 * s.hp_mult * g.hp).round();
    if base < SCRIPTED_LIFE {
        return n.clamp(1.0, (SCRIPTED_LIFE - 1) as f64) as i32;
    }
    n.clamp(1.0, i32::MAX as f64) as i32
}

pub fn attack_power(base: i32, s: &SizeSpec, g: &Globals) -> i32 {
    if let Some(d) = s.overrides.damage {
        return d;
    }
    if base <= 0 {
        return base;
    }
    (base as f64 * s.damage_mult * g.damage).round().clamp(1.0, i32::MAX as f64) as i32
}

pub fn move_speed(v: f32, s: &SizeSpec, g: &Globals) -> f32 {
    (v as f64 * s.speed_mult * g.speed) as f32
}

pub fn turn_speed(v: f32, s: &SizeSpec) -> f32 {
    (v as f64 * s.turn_speed_mult) as f32
}

pub fn interval(v: f32, s: &SizeSpec) -> f32 {
    if v <= 0.0 {
        return v;
    }
    ((v as f64 * s.attack_interval_mult) as f32).max(MIN_INTERVAL)
}

pub fn sight(v: f32, s: &SizeSpec) -> f32 {
    if v <= 0.0 {
        return v;
    }
    (v as f64 * s.sight_mult) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> SizeTable {
        SizeTable::parse(SIZES).unwrap()
    }

    fn plain(scale: f64) -> SizeSpec {
        SizeSpec {
            actor: "Enemy_C_XL_Test".to_string(),
            scale,
            hp_mult: scale,
            damage_mult: scale,
            speed_mult: 1.0 / scale,
            turn_speed_mult: 1.0 / scale,
            attack_interval_mult: scale,
            sight_mult: scale,
            hand_tuned: false,
            overrides: Overrides::default(),
        }
    }

    #[test]
    fn the_shipped_table_reads_with_79_kinds_and_unique_copy_names() {
        let t: SizeTable = all();
        assert_eq!(t.version, 1);
        assert_eq!(t.kinds.len(), 79);
        assert_eq!(t.pairs().len(), 314);
        assert_eq!(t.weights.values().sum::<u32>(), 100);
        assert_eq!(t.weights.get(&Tier::M), Some(&40));
        let mut names: Vec<&str> = t.pairs().iter().map(|p| p.2.actor.as_str()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 314);
        let mut stems: Vec<&str> = t.kinds.keys().map(|k| stem_of(k)).collect();
        stems.sort();
        stems.dedup();
        assert_eq!(stems.len(), 79);
        for (k, tier, s) in t.pairs() {
            assert!(s.scale.is_finite() && s.scale > 0.1 && s.scale < 4.0, "{k} {tier:?}");
            assert_eq!(s.scale < 1.0, matches!(tier, Tier::Xs | Tier::S), "{k} {tier:?} {}", s.scale);
        }
        assert_eq!(t.kinds.get("Enemy_Tailpasaran").map(|m| m.keys().copied().collect::<Vec<Tier>>()), Some(vec![Tier::L, Tier::Xl]));
    }

    #[test]
    fn names_round_trip_for_every_kind_and_tier() {
        let t: SizeTable = all();
        let mut n: usize = 0;
        for k in t.kinds.keys() {
            for tier in [Tier::Xs, Tier::S, Tier::L, Tier::Xl] {
                let a: String = sized_actor_name(k, tier);
                assert!(a.starts_with("Enemy_C_"), "{a}");
                assert_eq!(tier_of(&a), Some((tier, stem_of(k))));
                if t.spec(k, tier).is_some() {
                    assert_eq!(base_kind_of(&a, &t), Some(k.as_str()), "{a}");
                    n += 1;
                } else {
                    assert_eq!(base_kind_of(&a, &t), None, "{a}");
                }
            }
            assert_eq!(base_kind_of(k, &t), None, "{k}");
        }
        assert_eq!(n, 314);
        assert_eq!(sized_actor_name("Enemy_Stalfos", Tier::Xs), "Enemy_C_XS_Stalfos");
        assert_eq!(sized_actor_name("Enemy_C_MoblinClub", Tier::Xl), "Enemy_C_XL_MoblinClub");
        assert_eq!(sized_actor_name("Enemy_C_BeamosLongRange", Tier::L), "Enemy_C_L_BeamosLongRange");
        assert_eq!(base_kind_of("Enemy_C_XL_MoblinClub", &t), Some("Enemy_C_MoblinClub"));
        assert_eq!(base_kind_of("Enemy_C_M_Stalfos", &t), None);
        assert_eq!(base_kind_of("Enemy_C_XS_Nobody", &t), None);
        assert_eq!(base_kind_of("Enemy_C_XS_Tailpasaran", &t), None);
        assert_eq!(tier_of("Enemy_C_Leever"), None);
        assert_eq!(tier_of("Enemy_C_LeeverGiant"), None);
    }

    #[test]
    fn kinds_the_branch_cannot_place_are_dropped_and_named() {
        let (kept, gone): (SizeTable, Vec<String>) = all().keep(&|k: &str| k != "Enemy_Stalfos" && k != "Enemy_C_MoblinClub");
        assert_eq!(gone, vec!["Enemy_C_MoblinClub".to_string(), "Enemy_Stalfos".to_string()]);
        assert_eq!(kept.kinds.len(), 77);
        assert!(kept.spec("Enemy_Stalfos", Tier::Xs).is_none());
        let live: &SizeTable = table().unwrap();
        let d: &rd::Data = rd::data().unwrap();
        assert!(live.kinds.keys().all(|k| d.can_be_randomly_placed(k)));
        assert!(d.placeable().iter().all(|k| live.kinds.contains_key(&k.id)));
        assert_eq!(live.kinds.len(), d.placeable().len());
        let (_, dropped): (SizeTable, Vec<String>) = all().keep(&|k: &str| d.can_be_randomly_placed(k));
        assert_eq!(live.kinds.len() + dropped.len(), 79);
        eprintln!("enemy sizes: {} kinds kept on this branch, dropped {dropped:?}", live.kinds.len());
    }

    #[test]
    fn a_bad_table_is_refused_with_its_reason() {
        let good: &str = "{\"version\":1,\"weights\":{\"XS\":10,\"S\":20,\"M\":40,\"L\":20,\"XL\":10},\"kinds\":{\"Enemy_A\":{\"XL\":{\"actor\":\"Enemy_C_XL_A\",\"scale\":2,\"hp_mult\":2,\"damage_mult\":1.5,\"speed_mult\":0.7,\"turn_speed_mult\":0.7,\"attack_interval_mult\":1.3,\"sight_mult\":1.2,\"overrides\":{\"color_frame\":3,\"hp\":null,\"damage\":7,\"pins\":{\"GuardMaxAngle\":30}}}}}}";
        let t: SizeTable = SizeTable::parse(good).unwrap();
        let s: &SizeSpec = t.spec("Enemy_A", Tier::Xl).unwrap();
        assert_eq!(s.overrides.color_frame, Some(3.0));
        assert_eq!(s.overrides.damage, Some(7));
        assert_eq!(s.overrides.pins.len(), 1);
        assert!(SizeTable::parse(&good.replace("Enemy_C_XL_A", "Enemy_C_XL_B")).is_err());
        assert!(SizeTable::parse(&good.replace("\"scale\":2", "\"scale\":0")).is_err());
        assert!(SizeTable::parse(&good.replace("\"XL\":{\"actor\"", "\"M\":{\"actor\"")).is_err());
        assert!(SizeTable::parse(&good.replace("\"damage\":7", "\"damage\":0")).is_err());
        assert!(SizeTable::parse(&good.replace("\"version\":1", "\"version\":2")).is_err());
        let entry: &str = "{\"XL\":{\"actor\":\"Enemy_C_XL_A\",\"scale\":2,\"hp_mult\":2,\"damage_mult\":1.5,\"speed_mult\":0.7,\"turn_speed_mult\":0.7,\"attack_interval_mult\":1.3,\"sight_mult\":1.2,\"overrides\":{\"color_frame\":null,\"hp\":null,\"damage\":null,\"pins\":{}}}}";
        let twice: String = format!("{{\"version\":1,\"weights\":{{\"XS\":10,\"S\":20,\"M\":40,\"L\":20,\"XL\":10}},\"kinds\":{{\"Enemy_A\":{entry},\"Enemy_C_A\":{entry}}}}}");
        assert!(SizeTable::parse(&format!("{{\"version\":1,\"weights\":{{\"XS\":10,\"S\":20,\"M\":40,\"L\":20,\"XL\":10}},\"kinds\":{{\"Enemy_A\":{entry}}}}}")).is_ok());
        let e: String = SizeTable::parse(&twice).unwrap_err().to_string();
        assert!(e.contains("named by both"), "{e}");
    }

    #[test]
    fn life_rounds_clamps_below_the_scripted_line_and_stacks_with_the_global() {
        let g: Globals = Globals::ONE;
        assert_eq!(max_life(18, &plain(0.4), &g), 7);
        assert_eq!(max_life(1, &plain(0.4), &g), 1);
        assert_eq!(max_life(60, &plain(2.5), &g), 99);
        assert_eq!(max_life(150, &plain(2.5), &g), 375);
        assert_eq!(max_life(150, &plain(0.001), &g), 1);
        assert_eq!(max_life(0, &plain(2.5), &g), 0);
        assert_eq!(max_life(18, &plain(1.5), &Globals { hp: 2.0, ..g }), 54);
        assert_eq!(max_life(18, &plain(0.5), &Globals { hp: 0.25, ..g }), 2);
        let mut o: SizeSpec = plain(2.5);
        o.overrides.hp = Some(5);
        assert_eq!(max_life(18, &o, &Globals { hp: 3.0, ..g }), 5);
    }

    #[test]
    fn damage_rounds_never_drops_below_one_and_stacks_with_the_global() {
        let g: Globals = Globals::ONE;
        assert_eq!(attack_power(2, &plain(0.4), &g), 1);
        assert_eq!(attack_power(1, &plain(0.1), &g), 1);
        assert_eq!(attack_power(4, &plain(1.733), &g), 7);
        assert_eq!(attack_power(0, &plain(2.0), &g), 0);
        assert_eq!(attack_power(2, &plain(1.5), &Globals { damage: 2.0, ..g }), 6);
        let mut o: SizeSpec = plain(0.4);
        o.overrides.damage = Some(9);
        assert_eq!(attack_power(2, &o, &g), 9);
    }

    #[test]
    fn speed_turn_interval_and_sight_follow_their_multipliers() {
        let s: SizeSpec = plain(2.0);
        let g: Globals = Globals::ONE;
        assert_eq!(move_speed(6.0, &s, &g), 3.0);
        assert_eq!(move_speed(-3.0, &s, &g), -1.5);
        assert_eq!(move_speed(6.0, &s, &Globals { speed: 1.5, ..g }), 4.5);
        assert_eq!(turn_speed(240.0, &s), 120.0);
        assert_eq!(interval(60.0, &s), 120.0);
        assert_eq!(interval(6.0, &plain(0.4)), MIN_INTERVAL);
        assert_eq!(interval(0.0, &s), 0.0);
        assert_eq!(interval(-1.0, &s), -1.0);
        assert_eq!(sight(50.0, &s), 100.0);
        assert_eq!(sight(-1.0, &s), -1.0);
    }
}
