use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Recipe};
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::staging::Out;

pub const BASE: &str = "Enemy_LikeLike";
pub const CLASS: &str = "Enemy_C_LikeLike";
pub const SLOPE_DONOR: &str = "Enemy_Tektite_Red";
const RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_LikeLike.json");

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn sources() -> Vec<String> {
    vec![pk::pack_of(BASE), pk::pack_of(SLOPE_DONOR)]
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

pub fn slope_file(class: &str) -> String {
    format!("Game/FittingModelToSlopeParam/{class}.game__component__FittingModelToSlopeParam.bgyml")
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    let r: Recipe = parse(RECIPE).map_err(|e| E::Msg(format!("likelike recipe: {e}")))?;
    let (m, notes): (Made, Vec<fa::Note>) = fa::stage(rf, have, rst, &r).map_err(|f| E::Msg(f.to_string()))?;
    if !notes.is_empty() {
        return Err(E::Msg(format!("likelike recipe: unexpected notes: {notes:?}")));
    }
    Ok(m)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, placed: &[&str]) -> Res<usize> {
    if !placed.contains(&CLASS) {
        return Ok(0);
    }
    pk::write_staged(rf, pk, rst, "likelike: missing size table", stage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byml::{Byml as By, Node as Nd};
    use crate::rsizetable;
    use crate::sarc::{self, Entry};

    const SLOPE_KEY: &str = "FittingModelToSlopeRef";
    const MAX_PITCH_DEG: f32 = 30.0;
    const MAX_ROLL_DEG: f32 = 30.0;
    const LERP_RATIO: f32 = 0.15;
    const RAY_LEN: f32 = 2.5;
    const RAY_Y_OFFSET: f32 = 1.0;
    const FITTING_METHOD: u32 = 1_258_993_814;
    const CCT_HEIGHT_STEP: f32 = 0.85;

    #[test]
    fn feat_likelike_clone_adds_slope_alignment_and_widens_vertical_sight() {
        let r: Recipe = parse(RECIPE).unwrap();
        assert_eq!((r.enemy.as_str(), r.base.as_str()), (CLASS, BASE));
        let Some(root) = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from).filter(|p| p.is_dir()) else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let made: Made = stage(&mut rf, &|_| None, &rst).unwrap();
        let out: &Out = made.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
        let own: &Entry = es.iter().find(|e| e.name == pk::actor_file(CLASS)).unwrap();
        let ay: By = By::parse(&own.data).unwrap();
        let expected_ref: String = format!("?{}", slope_file(CLASS));
        assert_eq!(ay.root.get("Components").and_then(|c| c.get(SLOPE_KEY)).and_then(Nd::as_str), Some(expected_ref.as_str()));
        let sf: &Entry = es.iter().find(|e| e.name == slope_file(CLASS)).unwrap();
        let sy: By = By::parse(&sf.data).unwrap();
        assert_eq!(sy.root.get("ApplyToPitch"), Some(&Nd::Bool(true)));
        assert_eq!(sy.root.get("ApplyToRoll"), Some(&Nd::Bool(true)));
        assert_eq!(sy.root.get("IsAllowStranding"), Some(&Nd::Bool(true)));
        assert_eq!(sy.root.get("RayCastBoneName").and_then(Nd::as_str), Some("Root"));
        assert_eq!(sy.root.get("FittingMethod"), Some(&Nd::U32(FITTING_METHOD)));
        assert_eq!(sy.root.get("FrontLeftBoneName").and_then(Nd::as_str), Some("Leg_O_2"));
        assert_eq!(sy.root.get("FrontRightBoneName").and_then(Nd::as_str), Some("Leg_C_2"));
        assert_eq!(sy.root.get("BackLeftBoneName").and_then(Nd::as_str), Some("Leg_K_2"));
        assert_eq!(sy.root.get("BackRightBoneName").and_then(Nd::as_str), Some("Leg_G_2"));
        assert_eq!(sy.root.get("MaxPitchDegree"), Some(&Nd::F32(MAX_PITCH_DEG)));
        assert_eq!(sy.root.get("MaxRollDegree"), Some(&Nd::F32(MAX_ROLL_DEG)));
        assert_eq!(sy.root.get("LerpRatioUntilFit"), Some(&Nd::F32(LERP_RATIO)));
        assert_eq!(sy.root.get("RayCastLength"), Some(&Nd::F32(RAY_LEN)));
        assert_eq!(sy.root.get("RayCastStartPosYOffset"), Some(&Nd::F32(RAY_Y_OFFSET)));
        let perc: &Entry = es.iter().find(|e| e.name.contains("PerceptionReceiverParam/Enemy_C_LikeLike")).unwrap();
        let py: By = By::parse(&perc.data).unwrap();
        let sp: &Nd = py.root.get("SightParam").unwrap();
        assert_eq!(sp.get("DiscoverVerticalRangeMax"), Some(&Nd::F32(6.0)));
        assert_eq!(sp.get("DiscoverVerticalRangeMin"), Some(&Nd::F32(-6.0)));
        assert_eq!(sp.get("TrackVerticalRangeMin"), Some(&Nd::F32(-10.0)));
        let shape: &Entry = es.iter().find(|e| e.name == format!("Phive/ShapeParam/{CLASS}.phive__ShapeParam.bgyml")).unwrap();
        let shy: By = By::parse(&shape.data).unwrap();
        let prism: &Nd = &shy.root.get("Prism").and_then(Nd::as_arr).unwrap()[0];
        assert_eq!(prism.get("HeightStep"), Some(&Nd::F32(CCT_HEIGHT_STEP)));
        assert_eq!(prism.get("Radius"), Some(&Nd::F32(1.35)));
    }

    #[test]
    fn feat_likelike_stage_builds_and_sizes_from_romfs() {
        let Some(root) = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from).filter(|p| p.is_dir()) else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let made: Made = stage(&mut rf, &|_| None, &rst).unwrap();
        assert!(made.outs.iter().any(|o| o.path == pk::pack_of(CLASS)));
        assert!(!made.outs.iter().any(|o| o.path == pk::pack_of(BASE)));
        assert!(made.sizes.iter().any(|(p, _)| p == &slope_file(CLASS)));
        assert!(made.sizes.iter().any(|(p, _)| p == &pk::pack_of(CLASS)));
        assert!(pk::sized(&mut rf, &mut rst, &made).unwrap() >= made.sizes.len());
    }
}
