use crate::custom_enemies::kit::{self, RetargetSpec};
use crate::custom_enemies::pack as pk;
use crate::error::{Error as E, Res};
use crate::json::Json;
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::Entry;
use crate::staging::Out;

pub const BASE: &str = "Enemy_Gibdo";
pub const CLASS: &str = "Enemy_C_BombchuGibdo";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub donor_project: String,
    pub donor_fmdb: String,
    pub ridable_bone: String,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            donor_project: "Npc_Hylia_WN_008".to_string(),
            donor_fmdb: "Npc_Hylia_WN_008".to_string(),
            ridable_bone: "Root".to_string(),
        }
    }
}

impl Config {
    pub fn validate(&self) -> Res<()> {
        for (name, val) in [("donor_project", &self.donor_project), ("donor_fmdb", &self.donor_fmdb), ("ridable_bone", &self.ridable_bone)] {
            if val.is_empty() || val.contains('/') || val.contains('\\') || val.contains("..") {
                return Err(E::Msg(format!("bombchu gibdo config: invalid {name} '{val}'")));
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Json {
        Json::obj()
            .with("donor_project", self.donor_project.as_str().into())
            .with("donor_fmdb", self.donor_fmdb.as_str().into())
            .with("ridable_bone", self.ridable_bone.as_str().into())
    }

    pub fn from_json(j: &Json) -> Res<Config> {
        let entries: &[(String, Json)] = j.as_obj().ok_or_else(|| E::Msg("bombchu gibdo config: root must be a JSON object".to_string()))?;
        let mut cfg: Config = Config::default();
        for (k, v) in entries {
            let s: &str = v.as_str().ok_or_else(|| E::Msg(format!("bombchu gibdo config: {k} must be a string")))?;
            match k.as_str() {
                "donor_project" => cfg.donor_project = s.to_string(),
                "donor_fmdb" => cfg.donor_fmdb = s.to_string(),
                "ridable_bone" => cfg.ridable_bone = s.to_string(),
                other => return Err(E::Msg(format!("bombchu gibdo config: unknown field '{other}'"))),
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }
}

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

pub fn build_with(base: &[Entry], from: &str, class: &str, cfg: &Config) -> Res<Vec<Entry>> {
    cfg.validate()?;
    let spec: RetargetSpec<'_> = RetargetSpec {
        model_base: BASE,
        donor_project: &cfg.donor_project,
        donor_fmdb: &cfg.donor_fmdb,
        anim_base: "Enemy_ReDead",
        retarget_proj: "Enemy_ReDead_Animation",
        physics_base: "Enemy_ReDead",
        ridable_fix: Some(("Enemy_ReDead", "PlayerRide", &cfg.ridable_bone)),
    };
    let mut out: Vec<Entry> = base.to_vec();
    let comps: Vec<(&str, String)> = kit::retarget_npc_model(&mut out, base, class, &spec)?;
    out.push(Entry { name: pk::actor_file(class), data: pk::actor_param_with(from, &comps)? });
    Ok(out)
}

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    build_with(base, from, class, &Config::default())
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    pk::write_with(rf, pk, rst, classes, base_of, build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byml::{Byml, Node};
    use crate::pickup_pack::rows::{self, ACTOR_INFO};
    use std::path::PathBuf as PB;

    #[test]
    fn bombchu_gibdo_is_hand_only_and_excluded_from_random_pool() {
        let d: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data().unwrap();
        assert!(!d.can_be_randomly_placed(CLASS));
        assert!(d.can_be_hand_placed(CLASS));
        assert!(!d.placeable().iter().any(|k| k.id == CLASS));
        assert!(!crate::enemy_rando::plan::eligible_kinds(d, None).iter().any(|k| k.id == CLASS));
    }

    #[test]
    fn bombchu_gibdo_stages_strips_lookik_and_syncs_actor_info() {
        let Some(dir) = ootrr_game::test_romfs::env_os().map(PB::from) else { return };
        if !dir.is_dir() {
            return;
        }
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let m: pk::Made = pk::stage_with(&mut rf, &|_| None, &rst, &[CLASS], base_of, build).unwrap();
        let out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
        let es: Vec<Entry> = crate::sarc::parse(&raw).unwrap();

        assert!(es.iter().any(|e| e.name == pk::actor_file(CLASS)));
        assert!(es.iter().any(|e| e.name == kit::ridable_file(CLASS)));

        let cs: &Entry = es.iter().find(|e| e.name == kit::cs_file(CLASS)).unwrap();
        let csy: Byml = Byml::parse(&cs.data).unwrap();
        assert!(csy.root.get("LookIKControllerNamePathAry").is_none());
        assert!(csy.root.get("HelperBoneControlBoneGroup").is_none());
        if let Node::Map(entries) = &csy.root {
            assert!(!entries.iter().any(|(k, _)| k.starts_with("Cloth")));
        }

        let mi: &Entry = es.iter().find(|e| e.name == kit::model_file(CLASS)).unwrap();
        let miy: Byml = Byml::parse(&mi.data).unwrap();
        assert_eq!(miy.root.get("ModelProjectName").and_then(Node::as_str), Some("Npc_Hylia_WN_008"));
        assert_eq!(miy.root.get("FmdbName").and_then(Node::as_str), Some("Npc_Hylia_WN_008"));

        let ap: &Entry = es.iter().find(|e| e.name == kit::anim_file(CLASS)).unwrap();
        let apy: Byml = Byml::parse(&ap.data).unwrap();
        let res: &[Node] = apy.root.get("AnimationResources").and_then(Node::as_arr).unwrap();
        let rd: &Node = res.iter().find(|n| n.get("ModelProjectName").and_then(Node::as_str) == Some("Enemy_ReDead_Animation")).unwrap();
        assert_eq!(rd.get("IsRetarget"), Some(&Node::Bool(true)));
        assert_eq!(rd.get("RetargetModel").and_then(Node::as_str), Some("Skeleton"));

        let rb: &Entry = es.iter().find(|e| e.name == kit::ridable_file(CLASS)).unwrap();
        let rby: Byml = Byml::parse(&rb.data).unwrap();
        let rb_str: String = format!("{:?}", rby.root);
        assert!(rb_str.contains("Root"));
        assert!(!rb_str.contains("PlayerRide"));

        let ai_out: &Out = m.outs.iter().find(|o| o.path == ACTOR_INFO).unwrap();
        let ai_raw: Vec<u8> = rf.zs.decompress(&ai_out.z).unwrap();
        let aiy: Byml = Byml::parse(&ai_raw).unwrap();
        let row: &Node = rows::need(&aiy, CLASS, ACTOR_INFO).unwrap();
        assert_eq!(row.get("ModelProjectName").and_then(Node::as_str), Some("Npc_Hylia_WN_008"));
        assert_eq!(row.get("FmdbName").and_then(Node::as_str), Some("Npc_Hylia_WN_008"));

        let base_raw: Vec<u8> = rf.read_zs(&pk::pack_of(BASE)).unwrap();
        let base_es: Vec<Entry> = crate::sarc::parse(&base_raw).unwrap();
        let def_es: Vec<Entry> = build_with(&base_es, BASE, CLASS, &Config::default()).unwrap();
        let ship_es: Vec<Entry> = build(&base_es, BASE, CLASS).unwrap();
        assert_eq!(crate::sarc::write(&def_es).unwrap(), crate::sarc::write(&ship_es).unwrap());
    }

    #[test]
    fn feat_bombchu_gibdo_config_roundtrips_json_and_rejects_invalid_values() {
        let def: Config = Config::default();
        let text: String = def.to_json().pretty();
        let back: Config = Config::from_json(&crate::json::parse(&text).unwrap()).unwrap();
        assert_eq!(back, def);

        let partial: Config = Config::from_json(&crate::json::parse(r#"{"ridable_bone": "Spine_1"}"#).unwrap()).unwrap();
        assert_eq!(partial.ridable_bone, "Spine_1");
        assert_eq!(partial.donor_project, def.donor_project);

        assert!(Config::from_json(&crate::json::parse(r#"{"ridable_bone": ""}"#).unwrap()).is_err());
        assert!(Config::from_json(&crate::json::parse(r#"{"donor_project": "../bad"}"#).unwrap()).is_err());
        assert!(Config::from_json(&crate::json::parse(r#"{"unknown": "x"}"#).unwrap()).is_err());
    }
}
