use crate::custom_enemies::kit::{self, Graph};
use crate::custom_enemies::pack as pk;
use crate::error::{Error as E, Res};
use crate::json::Json;
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const BASE: &str = "Obj_GossipStone_A_01";
pub const CLASS: &str = "Enemy_C_MimicGossipStone";
pub const DONOR: &str = kit::BOMB_DONOR;
pub const INFO_BASE: &str = "GossipStone";
pub const ROOT_DST: &str = "AI/Enemy_C_MimicGossipStone.root.ainb";
pub const IGNITION_AS: &str = "Launch_Ignition";
pub const DEATH_REF: &str = "?Component/DeathParam/EnemyCommon.game__component__DeathParam.bgyml";
pub const LOGIC_REF: &str = "Work/Logic/NodeDefinition/Node/ActorLogicSimpleActor.aidefn";
pub const GAME_DATA_REF: &str = "?Component/ActorGameDataSetting/BancResetNoItemWarp.game__component__ActorGameDataSetting.bgyml";

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub arm_distance_m: f32,
    pub flash_frames: f32,
    pub strobe_period_frames: f32,
    pub climb_frames: f32,
    pub climb_speed_mps: f32,
    pub dive_speed_mps: f32,
    pub impact_distance_m: f32,
    pub max_dive_frames: f32,
    pub fuse_frames: f32,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            arm_distance_m: 7.5,
            flash_frames: 35.0,
            strobe_period_frames: 6.0,
            climb_frames: 45.0,
            climb_speed_mps: 7.0,
            dive_speed_mps: 10.0,
            impact_distance_m: 2.2,
            max_dive_frames: 90.0,
            fuse_frames: 1.0,
        }
    }
}

const POSITIVE: [&str; 4] = ["arm_distance_m", "climb_speed_mps", "dive_speed_mps", "impact_distance_m"];

impl Config {
    fn fields(&self) -> [(&'static str, f32); 9] {
        [
            ("arm_distance_m", self.arm_distance_m),
            ("flash_frames", self.flash_frames),
            ("strobe_period_frames", self.strobe_period_frames),
            ("climb_frames", self.climb_frames),
            ("climb_speed_mps", self.climb_speed_mps),
            ("dive_speed_mps", self.dive_speed_mps),
            ("impact_distance_m", self.impact_distance_m),
            ("max_dive_frames", self.max_dive_frames),
            ("fuse_frames", self.fuse_frames),
        ]
    }

    fn field_mut(&mut self, k: &str) -> Option<&mut f32> {
        match k {
            "arm_distance_m" => Some(&mut self.arm_distance_m),
            "flash_frames" => Some(&mut self.flash_frames),
            "strobe_period_frames" => Some(&mut self.strobe_period_frames),
            "climb_frames" => Some(&mut self.climb_frames),
            "climb_speed_mps" => Some(&mut self.climb_speed_mps),
            "dive_speed_mps" => Some(&mut self.dive_speed_mps),
            "impact_distance_m" => Some(&mut self.impact_distance_m),
            "max_dive_frames" => Some(&mut self.max_dive_frames),
            "fuse_frames" => Some(&mut self.fuse_frames),
            _ => None,
        }
    }

    pub fn validate(&self) -> Res<()> {
        for (name, val) in self.fields() {
            if POSITIVE.contains(&name) {
                if !val.is_finite() || val <= 0.0 {
                    return Err(E::Msg(format!("mimic gossip stone config: {name} must be positive and finite")));
                }
            } else if !val.is_finite() || val < 1.0 {
                return Err(E::Msg(format!("mimic gossip stone config: {name} must be at least 1 frame")));
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        let mut j: Json = Json::obj();
        for (name, val) in self.fields() {
            j = j.with(name, Json::Num(val as f64));
        }
        j
    }

    pub fn from_json(j: &Json) -> Res<Config> {
        let entries: &[(String, Json)] = j.as_obj().ok_or_else(|| E::Msg("mimic gossip stone config: root must be a JSON object".to_string()))?;
        let mut cfg: Config = Config::default();
        for (k, v) in entries {
            let n: f64 = v.as_f64().ok_or_else(|| E::Msg(format!("mimic gossip stone config: {k} must be a number")))?;
            let slot: &mut f32 = cfg.field_mut(k).ok_or_else(|| E::Msg(format!("mimic gossip stone config: unknown field '{k}'")))?;
            *slot = n as f32;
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

fn stem(path: &str) -> &str {
    let file: &str = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".ainb").unwrap_or(file)
}

fn build_root(raw: &[u8], cfg: &Config) -> Res<Vec<u8>> {
    let mut g: Graph = Graph::from_base(raw)?;
    let lod: usize = g.lod_forbid("mg lod")?;
    let poll: usize = g.wait_frames("mg poll", 3.0)?;
    let armed: usize = g.set_success("mg armed")?;
    let near: usize = g.when_within("mg arm", cfg.arm_distance_m, armed, poll)?;
    let wait: usize = g.sequential("mg wait", true, &[near])?;
    let talk: usize = g.disable_talk("mg talk")?;
    let strobe: usize = g.strobe_glow("mg flash strobe", cfg.strobe_period_frames)?;
    let flashed: usize = g.set_success("mg flashed")?;
    let flash: usize = g.frame_counter("mg flash", cfg.flash_frames, false, strobe, flashed)?;
    let cue: usize = g.oneshot_as("mg cue", IGNITION_AS)?;
    let lift: usize = g.set_velocity("mg lift", [0.0, cfg.climb_speed_mps, 0.0])?;
    let rising: usize = g.parallel("mg rising", 0, 0, &[cue, lift])?;
    let climbed: usize = g.set_success("mg climbed")?;
    let climb: usize = g.frame_counter("mg climb", cfg.climb_frames, false, rising, climbed)?;
    let dive: usize = g.homing_dive("mg dive", cfg.dive_speed_mps, cfg.impact_distance_m, cfg.max_dive_frames)?;
    let boom: usize = g.detonate_and_die("mg det", cfg.fuse_frames, cfg.strobe_period_frames)?;
    let run: usize = g.sequential("mg run", false, &[wait, talk, flash, climb, dive, boom])?;
    let top: usize = g.parallel("mg root", 0, 0, &[lod, run])?;
    g.finish(top, stem(ROOT_DST))
}

pub fn build_with(base: &[Entry], donor: &[Entry], from: &str, class: &str, cfg: &Config) -> Res<Vec<Entry>> {
    cfg.validate()?;
    let mut out: Vec<Entry> = base.to_vec();
    let ai_ref: (&str, String) = kit::attach_ai_root(&mut out, base, class, INFO_BASE, ROOT_DST, |raw: &[u8]| build_root(raw, cfg))?;
    let life_ref: (&str, String) = kit::override_life_with(&mut out, base, class, INFO_BASE, (kit::ONE_LIFE_FILE, kit::one_life()?), true, false)?;
    let mut comps: Vec<(&str, String)> = vec![
        ai_ref,
        life_ref,
        ("DeathRef", DEATH_REF.to_string()),
        ("ActorLogicNodeRef", LOGIC_REF.to_string()),
        ("ActorGameDataSetting", GAME_DATA_REF.to_string()),
    ];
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
    pk::write_staged(rf, pk, rst, "mimic gossip stone: no size table", |rf, have, t| stage(rf, have, t, &Config::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::byml::{Byml, Node};
    use std::path::PathBuf as PB;

    fn comp_str<'a>(ap: &'a Node, key: &str) -> Option<&'a str> {
        ap.get("Components").and_then(|c| c.get(key)).and_then(Node::as_str)
    }

    fn find<'a>(es: &'a [Entry], path: &str) -> &'a Entry {
        es.iter().find(|e| e.name == path).unwrap_or_else(|| panic!("no {path}"))
    }

    #[test]
    fn mimic_gossip_stone_is_hand_only_and_excluded_from_random_pool() {
        let d: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data().unwrap();
        assert!(!d.can_be_randomly_placed(CLASS));
        assert!(d.can_be_hand_placed(CLASS));
        assert!(!d.placeable().iter().any(|k| k.id == CLASS));
        assert_eq!(crate::custom_enemies::base_of(CLASS), Some(BASE));
    }

    #[test]
    fn mimic_gossip_stone_stages_a_launching_homing_bomb_stone() {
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

        let r: Ainb = Ainb::parse(&find(&es, ROOT_DST).data).unwrap();
        assert!(audit(&r).is_empty(), "{:?}", audit(&r));
        for (name, n) in [
            ("ExecuteLODForbidModelOnlyLODForAI", 1usize),
            ("OneShotAttentionSenderChangeValid", 1),
            ("ExecutePhysicsRigidBodySetVelocityMps", 2),
            ("QueryMathMulF32AndVector3f", 1),
            ("QueryShopGetPlayerPos", 2),
            ("ExecuteBarrelBombAI", 1),
            ("OneShotDeathRequestDeath", 1),
        ] {
            let mine: usize = r.find_els(name).len();
            assert!(mine >= n, "{name}: {mine}");
        }

        let info: Byml = Byml::parse(&find(&es, &kit::ai_info_file(CLASS)).data).unwrap();
        assert_eq!(info.root.get("RootAIRef").and_then(Node::as_str), Some("Work/AI/Root/Enemy/Enemy_C_MimicGossipStone.root.ain"));

        let ap: Byml = Byml::parse(&find(&es, &pk::actor_file(CLASS)).data).unwrap();
        let ai_ref: String = format!("?{}", kit::ai_info_file(CLASS));
        assert_eq!(comp_str(&ap.root, "AIInfoRef"), Some(ai_ref.as_str()));
        assert_eq!(comp_str(&ap.root, "DeathRef"), Some(DEATH_REF));
        assert_eq!(comp_str(&ap.root, "ActorLogicNodeRef"), Some(LOGIC_REF));
        assert_eq!(comp_str(&ap.root, "ActorGameDataSetting"), Some(GAME_DATA_REF));
        let chem_ref: String = format!("?{}", kit::chem_file(CLASS));
        assert_eq!(comp_str(&ap.root, "ChemicalRef"), Some(chem_ref.as_str()));

        let life_path: String = comp_str(&ap.root, "LifeRef").unwrap().trim_start_matches('?').to_string();
        let life: Byml = Byml::parse(&find(&es, &life_path).data).unwrap();
        assert!(life.root.get("InitInvincibilityType").is_none());
        assert_eq!(life.root.get("DamageParameters").and_then(Node::as_str), Some("Work/Life/DamageParameters/GossipStone.game__life__DamageParameters.gyml"));
        assert!(!es.iter().any(|e| e.name == format!("Life/DamageParameters/{CLASS}.game__life__DamageParameters.bgyml")));
    }

    #[test]
    fn feat_mimic_gossip_stone_config_roundtrips_json_and_rejects_invalid_values() {
        let def: Config = Config::default();
        assert_eq!(def.arm_distance_m, 7.5);
        assert_eq!(def.max_dive_frames, 90.0);
        let text: String = def.to_json().pretty();
        let back: Config = Config::from_json(&crate::json::parse(&text).unwrap()).unwrap();
        assert_eq!(back, def);
        let partial: Config = Config::from_json(&crate::json::parse(r#"{"dive_speed_mps": 12}"#).unwrap()).unwrap();
        assert_eq!(partial.dive_speed_mps, 12.0);
        assert_eq!(partial.climb_frames, def.climb_frames);
        assert!(Config::from_json(&crate::json::parse(r#"{"impact_distance_m": 0.0}"#).unwrap()).is_err());
        assert!(Config::from_json(&crate::json::parse(r#"{"climb_frames": 0.5}"#).unwrap()).is_err());
        assert!(Config::from_json(&crate::json::parse(r#"{"flash_frames": "8"}"#).unwrap()).is_err());
        assert!(Config::from_json(&crate::json::parse(r#"{"unknown_key": 1}"#).unwrap()).is_err());
    }
}
