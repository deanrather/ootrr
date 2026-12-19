use crate::byml::{Byml, Node};
use crate::custom_enemies::kit::{self, Graph};
use crate::custom_enemies::pack as pk;
use crate::error::{Error as E, Res};
use crate::json::Json;
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const BASE: &str = "Enemy_Keese";
pub const CLASS: &str = "Enemy_C_KamikazeKeese";
pub const DONOR: &str = kit::BOMB_DONOR;
pub const BSA_BASE: &str = "Keese";
pub const UTILITY_SRC: &str = "AI/Enemy_Keese.utility.root.ainb";
pub const UTILITY_DST: &str = "AI/Enemy_C_KamikazeKeese.utility.root.ainb";

const ARM_DISTANCE_M: f32 = 3.0;
const FUSE_FRAMES: f32 = 25.0;
const STROBE_PERIOD_FRAMES: f32 = 6.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub arm_distance_m: f32,
    pub fuse_frames: f32,
    pub strobe_period_frames: f32,
}

impl Default for Config {
    fn default() -> Config {
        Config { arm_distance_m: ARM_DISTANCE_M, fuse_frames: FUSE_FRAMES, strobe_period_frames: STROBE_PERIOD_FRAMES }
    }
}

fn j_f32(v: &Json, k: &str) -> Res<f32> {
    let n: f64 = v.as_f64().ok_or_else(|| E::Msg(format!("kamikaze keese config: {k} must be a number")))?;
    if !n.is_finite() {
        return Err(E::Msg(format!("kamikaze keese config: {k} must be finite")));
    }
    Ok(n as f32)
}

impl Config {
    pub fn validate(&self) -> Res<()> {
        if !self.arm_distance_m.is_finite() || self.arm_distance_m <= 0.0 {
            return Err(E::Msg("kamikaze keese config: arm_distance_m must be positive and finite".to_string()));
        }
        for (name, val) in [("fuse_frames", self.fuse_frames), ("strobe_period_frames", self.strobe_period_frames)] {
            if !val.is_finite() || val < 1.0 {
                return Err(E::Msg(format!("kamikaze keese config: {name} must be at least 1 frame")));
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        Json::obj()
            .with("arm_distance_m", Json::Num(self.arm_distance_m as f64))
            .with("fuse_frames", Json::Num(self.fuse_frames as f64))
            .with("strobe_period_frames", Json::Num(self.strobe_period_frames as f64))
    }

    pub fn from_json(j: &Json) -> Res<Config> {
        let entries: &[(String, Json)] = j.as_obj().ok_or_else(|| E::Msg("kamikaze keese config: root must be a JSON object".to_string()))?;
        let mut cfg: Config = Config::default();
        for (k, v) in entries {
            match k.as_str() {
                "arm_distance_m" => cfg.arm_distance_m = j_f32(v, k)?,
                "fuse_frames" => cfg.fuse_frames = j_f32(v, k)?,
                "strobe_period_frames" => cfg.strobe_period_frames = j_f32(v, k)?,
                other => return Err(E::Msg(format!("kamikaze keese config: unknown field '{other}'"))),
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }
}

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn sources() -> Vec<String> {
    vec![pk::pack_of(BASE), pk::pack_of(DONOR)]
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

fn find<'a>(base: &'a [Entry], path: &str) -> Res<&'a Entry> {
    base.iter()
        .find(|e| e.name == path)
        .ok_or_else(|| E::Msg(format!("kamikaze keese: pack has no {path}")))
}

fn stem(path: &str) -> &str {
    let file: &str = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".ainb").unwrap_or(file)
}

fn ain_work(path: &str) -> String {
    format!("Work/AI/Root/Enemy/{}.ain", stem(path))
}

fn build_utility(raw: &[u8], cfg: &Config) -> Res<Vec<u8>> {
    kit::attach_parallel(raw, stem(UTILITY_DST), "kk root", |g: &mut Graph| {
        let det: usize = g.detonate_and_die("kk det", cfg.fuse_frames, cfg.strobe_period_frames)?;
        let poll: usize = g.wait_frames("kk poll", 3.0)?;
        let arm: usize = g.when_within("kk arm", cfg.arm_distance_m, det, poll)?;
        g.sequential("kk watch", true, &[arm])
    })
}

pub fn build_with(base: &[Entry], donor: &[Entry], from: &str, class: &str, cfg: &Config) -> Res<Vec<Entry>> {
    cfg.validate()?;
    let mut out: Vec<Entry> = base.to_vec();
    out.push(Entry { name: UTILITY_DST.to_string(), data: build_utility(&find(base, UTILITY_SRC)?.data, cfg)? });
    let bsa_ref: (&str, String) = kit::override_bsa(&mut out, base, class, BSA_BASE, |by: &mut Byml| {
        by.root.set("UtilityAinPath", Node::Str(ain_work(UTILITY_DST)));
        Ok(())
    })?;
    let mut comps: Vec<(&str, String)> = vec![bsa_ref];
    comps.extend(kit::bomb_support(&mut out, base, donor, from, class)?);
    out.push(Entry { name: pk::actor_file(class), data: pk::actor_param_with(from, &comps)? });
    Ok(out)
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, cfg: &Config) -> Res<pk::Made> {
    let dz: Vec<u8> = pk::read_z(rf, have, &pk::pack_of(DONOR))?;
    let draw: Vec<u8> = rf.zs.decompress(&dz)?;
    let donor: Vec<Entry> = sarc::parse(&draw)?;
    pk::stage_one(rf, have, rst, CLASS, BASE, |b, f, c| build_with(b, &donor, f, c, cfg))
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    if !classes.contains(&CLASS) {
        return Ok(0);
    }
    pk::write_staged(rf, pk, rst, "kamikaze keese: no size table", |rf, have, t| stage(rf, have, t, &Config::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{audit, Ainb};
    use std::path::PathBuf as PB;

    #[test]
    fn kamikaze_keese_is_hand_only_and_excluded_from_random_pool() {
        let d: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data().unwrap();
        assert!(!d.can_be_randomly_placed(CLASS));
        assert!(d.can_be_hand_placed(CLASS));
        assert!(!d.placeable().iter().any(|k| k.id == CLASS));
        assert!(!crate::enemy_rando::plan::eligible_kinds(d, None).iter().any(|k| k.id == CLASS));
        assert_eq!(crate::custom_enemies::base_of(CLASS), Some(BASE));
    }

    #[test]
    fn kamikaze_keese_stages_a_self_detonating_keese_with_bomb_chemistry() {
        let Some(dir) = ootrr_game::test_romfs::env_os().map(PB::from) else { return };
        if !dir.is_dir() {
            return;
        }
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let m: pk::Made = stage(&mut rf, &|_| None, &rst, &Config::default()).unwrap();
        let out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();

        let u: Ainb = Ainb::parse(&find(&es, UTILITY_DST).unwrap().data).unwrap();
        assert!(audit(&u).is_empty(), "{:?}", audit(&u));
        assert_eq!(u.find_els("ExecuteBarrelBombAI").len(), 1);
        assert_eq!(u.find_els("OneShotDeathRequestDeath").len(), 1);
        assert_eq!(u.find_els("QueryTargetGetTargetInfoActor").len(), 1);
        assert_eq!(u.find_els("ExecuteSetModelExtraColor").len(), 2);

        let ap: Byml = Byml::parse(&find(&es, &pk::actor_file(CLASS)).unwrap().data).unwrap();
        let comps: &Node = ap.root.get("Components").unwrap();
        let chem_ref: String = format!("?{}", kit::chem_file(CLASS));
        let gpt_ref: String = format!("?{}", kit::table_file(CLASS));
        assert_eq!(comps.get("ChemicalRef").and_then(Node::as_str), Some(chem_ref.as_str()));
        assert_eq!(comps.get("GameParameterTableRef").and_then(Node::as_str), Some(gpt_ref.as_str()));

        let bsa: Byml = Byml::parse(&find(&es, &format!("Component/BSAParam/{CLASS}.game__component__BSAParam.bgyml")).unwrap().data).unwrap();
        assert_eq!(bsa.root.get("UtilityAinPath").and_then(Node::as_str), Some("Work/AI/Root/Enemy/Enemy_C_KamikazeKeese.utility.root.ain"));

        let chem: Byml = Byml::parse(&find(&es, &kit::chem_file(CLASS)).unwrap().data).unwrap();
        let objs: &[Node] = chem.root.get("Object").and_then(Node::as_arr).unwrap();
        let bomb: &Node = objs.iter().find(|o| o.get("Name").and_then(Node::as_str) == Some(kit::BOMB_OBJECT)).unwrap();
        assert_eq!(bomb.get("ChemicalMaterial").and_then(Node::as_str), Some("Work/Chemical/MaterialParam/Enemy_DodongoCommon.game__chm__MaterialParam.gyml"));
        assert_eq!(bomb.get("RequestDeathIfExploded"), Some(&Node::Bool(true)));
        assert_eq!(bomb.get("RequestDeathIfBurned"), Some(&Node::Bool(true)));
        for f in kit::BOMB_FILES {
            assert!(es.iter().any(|e| e.name == f), "{f}");
        }
        let mat: Byml = Byml::parse(&find(&es, kit::BOMB_FILES[0]).unwrap().data).unwrap();
        assert_eq!(mat.root.get("IsExplode"), Some(&Node::Bool(true)));

        let gpt: Byml = Byml::parse(&find(&es, &kit::table_file(CLASS)).unwrap().data).unwrap();
        let atk_ref: String = format!("?{}", kit::attack_file(CLASS));
        assert_eq!(gpt.root.get("Components").and_then(|c| c.get("gamebalance_AttackParam")).and_then(Node::as_str), Some(atk_ref.as_str()));
        let atk: Byml = Byml::parse(&find(&es, &kit::attack_file(CLASS)).unwrap().data).unwrap();
        let ps: &[Node] = atk.root.get("AttackParams").and_then(Node::as_arr).unwrap();
        let blast: &Node = ps.last().unwrap();
        assert_eq!(blast.get("AttackType"), Some(&Node::U32(kit::BOMB_ATTACK_TYPE)));
        assert_eq!(blast.get("DamageType"), Some(&Node::U32(kit::BOMB_DAMAGE_TYPE)));
        assert_eq!(blast.get("DamageIntensity"), Some(&Node::U32(3543797219)));
        assert_eq!(blast.get("KnockbackIntensity"), Some(&Node::U32(957022509)));

        let base_raw: Vec<u8> = rf.read_zs(&pk::pack_of(BASE)).unwrap();
        let base_es: Vec<Entry> = sarc::parse(&base_raw).unwrap();
        let base_atk: Byml = Byml::parse(&find(&base_es, "GameBalance/AttackParam/Keese.game__gamebalance__AttackParam.bgyml").unwrap().data).unwrap();
        assert_eq!(base_atk.root.get("AttackParams").and_then(Node::as_arr).unwrap().len() + 1, ps.len());
        let donor_raw: Vec<u8> = rf.read_zs(&pk::pack_of(DONOR)).unwrap();
        let donor_es: Vec<Entry> = sarc::parse(&donor_raw).unwrap();
        assert!(kit::bomb_support(&mut es.clone(), &es, &donor_es, CLASS, CLASS).is_err());
    }

    #[test]
    fn feat_kamikaze_keese_config_roundtrips_json_and_rejects_invalid_values() {
        let def: Config = Config::default();
        assert_eq!(def.arm_distance_m, 3.0);
        assert_eq!(def.fuse_frames, 25.0);
        assert_eq!(def.strobe_period_frames, 6.0);
        let text: String = def.to_json().pretty();
        let back: Config = Config::from_json(&crate::json::parse(&text).unwrap()).unwrap();
        assert_eq!(back, def);

        let partial: Config = Config::from_json(&crate::json::parse(r#"{"fuse_frames": 30}"#).unwrap()).unwrap();
        assert_eq!(partial.fuse_frames, 30.0);
        assert_eq!(partial.arm_distance_m, def.arm_distance_m);

        assert!(Config::from_json(&crate::json::parse(r#"{"arm_distance_m": 0.0}"#).unwrap()).is_err());
        assert!(Config::from_json(&crate::json::parse(r#"{"fuse_frames": 0.5}"#).unwrap()).is_err());
        assert!(Config::from_json(&crate::json::parse(r#"{"strobe_period_frames": "8"}"#).unwrap()).is_err());
        assert!(Config::from_json(&crate::json::parse(r#"{"unknown_key": 1}"#).unwrap()).is_err());
    }
}
