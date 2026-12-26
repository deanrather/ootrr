use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Layers, Recipe};
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::staging::Out;

pub const BASE: &str = "Enemy_Moblin_Club";
pub const CLASS: &str = "Enemy_C_MoblinClub";
pub const KIND: &str = CLASS;
const RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_MoblinClub.json");

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

pub fn stage_with(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, layers: &Layers) -> Res<Made> {
    let r: Recipe = parse(RECIPE).map_err(|e| E::Msg(format!("club moblin recipe: {e}")))?;
    let r: Recipe = layers.resolve(&r).map_err(|e| E::Msg(e.to_string()))?;
    let (m, _notes): (Made, Vec<fa::Note>) = fa::stage_layers(rf, have, rst, &r, layers).map_err(|f| E::Msg(f.to_string()))?;
    Ok(m)
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    stage_with(rf, have, rst, &Layers::default())
}

pub fn write(rf: &mut Romfs, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str], layers: &Layers) -> Res<(usize, Vec<fa::StageRecord>)> {
    if !classes.contains(&CLASS) {
        return Ok((0, Vec::new()));
    }
    pk::write_staged_records(rf, pack, rst, "club moblin: no size table", |rf, have, t| stage_with(rf, have, t, layers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rsizetable;

    fn game() -> Option<Romfs> {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            eprintln!("OOTRR_ROMFS is not set: this game-file test is skipped");
            return None;
        };
        Some(Romfs::open(std::path::Path::new(&root)).unwrap())
    }

    #[test]
    fn club_moblin_recipe_parses_and_stages_for_class_only() {
        assert_eq!(base_of(CLASS), Some(BASE));
        assert_eq!(base_of(BASE), None);
        let r: Recipe = parse(RECIPE).unwrap();
        assert_eq!((r.enemy.as_str(), r.base.as_str()), (CLASS, BASE));
        let Some(mut rf) = game() else { return };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let m: Made = stage(&mut rf, &none, &rst).unwrap();
        assert!(m.outs.iter().any(|o| o.path == pk::pack_of(CLASS)));
        assert!(!m.outs.iter().any(|o| o.path == pk::pack_of(BASE)));
        assert!(!m.outs.iter().any(|o| o.path == pk::pack_of("Enemy_MoblinClub_ShockWave")));
        let sw: &Out = m.outs.iter().find(|o| o.path == pk::pack_of("Enemy_C_MoblinClub_ShockWave")).unwrap();
        let sw_es: Vec<crate::sarc::Entry> = crate::sarc::parse(&rf.zs.decompress(&sw.z).unwrap()).unwrap();
        let atk: &crate::sarc::Entry = sw_es.iter().find(|e| e.name == "Phive/ShapeParam/Enemy_C_MoblinClub_ShockWave_Atk.phive__ShapeParam.bgyml").unwrap();
        let ay: crate::byml::Byml = crate::byml::Byml::parse(&atk.data).unwrap();
        let caps: &[crate::byml::Node] = ay.root.get("Capsule").and_then(crate::byml::Node::as_arr).unwrap();
        assert_eq!(caps.len(), 1);
        assert_eq!(caps[0].get("CenterA").and_then(|c| c.get("Y")), Some(&crate::byml::Node::F32(3.5)));
        assert_eq!(caps[0].get("CenterB").and_then(|c| c.get("Y")), Some(&crate::byml::Node::F32(-2.5)));
        assert_eq!(caps[0].get("Radius"), Some(&crate::byml::Node::F32(1.0)));
        let sh: &crate::sarc::Entry = sw_es.iter().find(|e| e.name == "Component/SensorHitParam/Enemy_C_MoblinClub_ShockWave.game__component__SensorHitParam.bgyml").unwrap();
        let shy: crate::byml::Byml = crate::byml::Byml::parse(&sh.data).unwrap();
        assert_eq!(shy.root.get("IsIgnoreOcclusionCheckAtHit"), Some(&crate::byml::Node::Bool(true)));
        let dir: std::path::PathBuf = std::env::temp_dir().join("ootrr-moblin-club-t16-empty");
        let _ = std::fs::remove_dir_all(&dir);
        let pack: Pack = Pack::begin(&dir, "0100000000000000", "empty").unwrap();
        let mut opt: Option<Rst> = Some(rst);
        assert_eq!(write(&mut rf, &pack, &mut opt, &[], &Layers::default()).unwrap().0, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
