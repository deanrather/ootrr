use crate::difficulty as d;
use crate::enemy_rando::swap_mix::{self as mix, Mix};
use crate::error::{Error as E, Res};
use crate::heat::score::{ScoreKind, ScoreLine, ScoreSummary};
use crate::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeMod {
    pub id: &'static str,
    pub setting: &'static str,
    pub label: &'static str,
    pub flag: &'static str,
    pub points: i32,
}

const fn rm(id: &'static str, setting: &'static str, label: &'static str, flag: &'static str, points: i32) -> RuntimeMod {
    RuntimeMod { id, setting, label, flag, points }
}

pub const RUNTIME_MODS: [RuntimeMod; 8] = [
    rm("regen", d::REGEN, "Enemies regen", "Ootrr_Heat_Mod_Regen", 2),
    rm("backup", d::BACKUP, "Enemy backup", "Ootrr_Heat_Mod_Backup", 3),
    rm("no_bottles", d::NO_BOTTLES, "No combat bottles", "Ootrr_Heat_Mod_NoBottles", 3),
    rm("no_dupes", d::NO_DUPES, "No dupe items", "Ootrr_Heat_Mod_NoDupes", 1),
    rm("no_fairies", d::NO_FAIRIES, "No gossip fairies", "Ootrr_Heat_Mod_NoFairies", 1),
    rm("lose_heart", d::LOSE_HEART, "Lose heart on death", "Ootrr_Heat_Mod_LoseHeart", 3),
    rm("fireballs", d::FIREBALLS, "Fireball storms", "Ootrr_Heat_Mod_Fireballs", 3),
    rm("more_enemies", d::MORE, "More enemies", "Ootrr_Heat_Mod_MoreEnemies", 4),
];

const STATIC_TOGGLES: [(&str, &str, i32); 13] = [
    (d::NO_HEARTS, "No heart drops", 3),
    (d::NO_AMMO, "Limited ammo", 2),
    (d::NO_TARGET, "No Z-targeting", 4),
    (d::RESPAWN, "Enemies respawn sooner", 2),
    (d::MINIBOSSES, "Bosses spawn minibosses", 2),
    (d::MINIONS, "Bosses spawn minions", 2),
    (d::GATES, "Enemies block the way", 2),
    (d::CUCCO, "Short-tempered cuccos", 2),
    (d::FUSES, "Random fuses", 1),
    (d::SIZES_HEALTH, "Health follows size", 1),
    (d::FAIRY_HELPS, "Fairies help enemies", 1),
    (d::VOLVAGIA, "Volvagia roams", 1),
    (crate::frost::SETTING, "Ice traps", 2),
];

const BASE36: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
pub const HASH_LEN: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeatPlan {
    pub seed_heat: i32,
    pub init_runtime_heat: i32,
    pub total_heat: i32,
    pub seed_hash: String,
    pub starts_outside_house: bool,
    pub runtime_active: [bool; 8],
    pub static_lines: Vec<ScoreLine>,
}

impl HeatPlan {
    pub fn summary(&self) -> ScoreSummary {
        let mut lines: Vec<ScoreLine> = self.static_lines.clone();
        for (m, on) in RUNTIME_MODS.iter().zip(self.runtime_active) {
            if on {
                lines.push(ScoreLine { id: m.id, label: m.label, points: m.points, runtime_flag: Some(m.flag) });
            }
        }
        ScoreSummary::from_parts(ScoreKind::Heat, ScoreKind::Heat.tag(), self.seed_heat, self.init_runtime_heat, lines, self.seed_hash.clone())
    }
}

pub fn seed_hash(checksum_hex: &str) -> Res<String> {
    let head: &str = checksum_hex.get(..16).ok_or_else(|| E::Msg(format!("checksum {checksum_hex} is shorter than 16 hex digits")))?;
    if !head.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(E::Msg(format!("checksum {checksum_hex} does not start with 16 hex digits")));
    }
    let raw: u64 = u64::from_str_radix(head, 16).map_err(|e| E::Msg(format!("checksum {checksum_hex}: {e}")))?;
    let mut v: u64 = raw >> 2;
    let mut b: [u8; HASH_LEN] = [b'0'; HASH_LEN];
    for i in (0..HASH_LEN).rev() {
        b[i] = BASE36[(v % 36) as usize];
        v /= 36;
    }
    Ok(b.iter().map(|&c| c as char).collect())
}

fn scaled(pct: i64, step: i64, max: i64) -> i32 {
    if pct > d::NORMAL {
        ((pct - d::NORMAL) / step).clamp(1, max) as i32
    } else {
        0
    }
}

fn mix_points(v: &str) -> i32 {
    if v == mix::OFF {
        return 0;
    }
    match Mix::from_setting(v) {
        Mix::Vanilla => 0,
        Mix::Easier => 1,
        Mix::Shuffle => 2,
        Mix::PureRandom => 3,
        Mix::Harder => 4,
        Mix::Nightmare => 6,
    }
}

fn static_lines(s: &Settings) -> Res<Vec<ScoreLine>> {
    let hurt: i32 = match s.text(d::HURT)? {
        "double" => 3,
        "quadruple" => 6,
        "one_hit" => 12,
        _ => 0,
    };
    let sizes: i32 = match s.text(d::SIZES)? {
        "mild" => 1,
        "wild" => 2,
        _ => 0,
    };
    let timers: i32 = match s.text(d::timers::SETTING)? {
        "three_quarters" => 1,
        "half" => 2,
        _ => 0,
    };
    let mut all: Vec<(&'static str, &'static str, i32)> = vec![
        (d::HEALTH, "Enemy health", scaled(s.int(d::HEALTH)?, 50, 8)),
        (d::DAMAGE, "Enemy damage", scaled(s.int(d::DAMAGE)?, 50, 8)),
        (d::HURT, "Damage Link takes", hurt),
        (d::SPEED, "Enemy speed", scaled(s.int(d::SPEED)?, 25, 4)),
        (d::RANDOMIZER, "Random enemies", mix_points(s.text(d::RANDOMIZER)?)),
        (d::SIZES, "Random enemy sizes", sizes),
        (d::timers::SETTING, "Shorter timers", timers),
    ];
    for (id, label, points) in STATIC_TOGGLES {
        all.push((id, label, if s.flag(id)? { points } else { 0 }));
    }
    Ok(all.into_iter().filter(|l| l.2 > 0).map(|(id, label, points)| ScoreLine { id, label, points, runtime_flag: None }).collect())
}

fn runtime_on(s: &Settings, m: &RuntimeMod) -> Res<bool> {
    if m.setting == d::MORE {
        Ok(s.int(d::MORE)? > d::NORMAL)
    } else {
        s.flag(m.setting)
    }
}

pub fn compute(s: &Settings, checksum_hex: &str) -> Res<HeatPlan> {
    let static_lines: Vec<ScoreLine> = static_lines(s)?;
    let seed_heat: i32 = static_lines.iter().map(|l| l.points).sum();
    let mut runtime_active: [bool; 8] = [false; 8];
    let mut init_runtime_heat: i32 = 0;
    for (i, m) in RUNTIME_MODS.iter().enumerate() {
        let on: bool = runtime_on(s, m)?;
        runtime_active[i] = on;
        if on {
            init_runtime_heat += m.points;
        }
    }
    let starts_outside_house: bool = s.text("starting_age")? != "child" || s.flag(crate::spawn::SETTING)?;
    let seed_hash: String = seed_hash(checksum_hex)?;
    Ok(HeatPlan { seed_heat, init_runtime_heat, total_heat: seed_heat + init_runtime_heat, seed_hash, starts_outside_house, runtime_active, static_lines })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heat::MAX_RUNTIME_HEAT;
    use crate::settings::Value;

    const SUM: &str = "0123456789abcdef0123456789abcdef";

    fn with(vals: &[(&str, Value)]) -> Settings {
        let mut s: Settings = Settings::default();
        for (k, v) in vals {
            s.set(k, v.clone()).unwrap();
        }
        s
    }

    fn heat(vals: &[(&str, Value)]) -> HeatPlan {
        compute(&with(vals), SUM).unwrap()
    }

    #[test]
    fn runtime_mods_add_up_to_the_cap() {
        let n: i32 = RUNTIME_MODS.iter().map(|m| m.points).sum();
        assert_eq!(n, MAX_RUNTIME_HEAT);
        assert_eq!(n, 20);
    }

    #[test]
    fn default_settings_have_no_heat() {
        let p: HeatPlan = heat(&[]);
        assert_eq!((p.seed_heat, p.init_runtime_heat, p.total_heat), (0, 0, 0));
        assert!(p.static_lines.is_empty());
        assert_eq!(p.runtime_active, [false; 8]);
        assert!(!p.starts_outside_house);
        assert_eq!(p.summary().total(), 0);
    }

    #[test]
    fn every_runtime_mod_on_gives_twenty() {
        let mut vals: Vec<(&str, Value)> = RUNTIME_MODS.iter().filter(|m| m.setting != d::MORE).map(|m| (m.setting, Value::Bool(true))).collect();
        vals.push((d::MORE, Value::Int(200)));
        let p: HeatPlan = heat(&vals);
        assert_eq!(p.init_runtime_heat, 20);
        assert_eq!(p.seed_heat, 0);
        assert_eq!(p.total_heat, 20);
        assert_eq!(p.runtime_active, [true; 8]);
        let sm: ScoreSummary = p.summary();
        assert_eq!(sm.kind, ScoreKind::Heat);
        assert_eq!(sm.runtime_points, 20);
        assert_eq!(sm.lines.iter().filter(|l| l.runtime_flag.is_some()).count(), 8);
    }

    #[test]
    fn damage_taken_scores_by_choice() {
        for (v, want) in [("normal", 0), ("double", 3), ("quadruple", 6), ("one_hit", 12), ("god", 0)] {
            assert_eq!(heat(&[(d::HURT, Value::s(v))]).seed_heat, want, "{v}");
        }
    }

    #[test]
    fn enemy_health_scores_only_above_normal() {
        assert_eq!(heat(&[(d::HEALTH, Value::Int(25))]).seed_heat, 0);
        assert_eq!(heat(&[(d::HEALTH, Value::Int(300))]).seed_heat, 4);
        assert_eq!(heat(&[(d::HEALTH, Value::Int(500))]).seed_heat, 8);
        assert_eq!(heat(&[(d::DAMAGE, Value::Int(150))]).seed_heat, 1);
        assert_eq!(heat(&[(d::SPEED, Value::Int(150))]).seed_heat, 2);
    }

    #[test]
    fn choices_and_toggles_score() {
        assert_eq!(heat(&[(d::RANDOMIZER, Value::s("nightmare"))]).seed_heat, 6);
        assert_eq!(heat(&[(d::RANDOMIZER, Value::s("easier"))]).seed_heat, 1);
        assert_eq!(heat(&[(d::RANDOMIZER, Value::s("off"))]).seed_heat, 0);
        assert_eq!(heat(&[(d::timers::SETTING, Value::s("three_quarters"))]).seed_heat, 1);
        assert_eq!(heat(&[(d::timers::SETTING, Value::s("half"))]).seed_heat, 2);
        assert_eq!(heat(&[(crate::frost::SETTING, Value::Bool(true))]).seed_heat, 2);
        let p: HeatPlan = heat(&[(d::NO_TARGET, Value::Bool(true)), (d::NO_HEARTS, Value::Bool(true)), (d::HURT, Value::s("one_hit"))]);
        assert_eq!(p.seed_heat, 19);
        assert_eq!(p.static_lines.len(), 3);
        assert!(p.static_lines.iter().all(|l| l.runtime_flag.is_none()));
    }

    #[test]
    fn adult_or_random_spawn_starts_outside_the_house() {
        assert!(heat(&[("door_of_time_condition", Value::s("open")), ("starting_age", Value::s("adult"))]).starts_outside_house);
        assert!(heat(&[(crate::spawn::SETTING, Value::Bool(true))]).starts_outside_house);
    }

    #[test]
    fn seed_hash_is_twelve_base36_chars_and_stable() {
        let h: String = seed_hash(SUM).unwrap();
        assert_eq!(h.len(), HASH_LEN);
        assert!(h.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase()));
        assert_eq!(h, seed_hash(SUM).unwrap());
        assert_eq!(seed_hash("0000000000000000").unwrap(), "000000000000");
        assert_eq!(seed_hash("0000000000000090").unwrap(), "000000000010");
        assert_eq!(seed_hash("FFFFFFFFFFFFFFFF").unwrap().len(), HASH_LEN);
        assert_ne!(h, seed_hash("1123456789abcdef").unwrap());
        assert!(seed_hash("0123").is_err());
        assert!(seed_hash("+123456789abcdef0").is_err());
    }

    #[test]
    fn qr_payload_of_a_hot_seed_fits() {
        let p: HeatPlan = heat(&[(d::HURT, Value::s("one_hit")), (d::HEALTH, Value::Int(500)), (d::DAMAGE, Value::Int(500))]);
        let sm: ScoreSummary = p.summary();
        let q: String = sm.format_qr_payload(sm.total(), true).unwrap();
        assert!(q.len() <= 20, "{q}");
        assert!(q.starts_with(&p.seed_hash) && q.ends_with('P'));
    }
}
