use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Layers, Recipe};
use crate::modpack::Pack;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::Rst;
use crate::staging::Out;

pub const BASE: &str = "Enemy_MiddleBoss_BigOcto";
pub const CLASS: &str = "Enemy_C_BigOcto";
pub const KIND: &str = CLASS;

pub const BRAIN: &str = "AI/Enemy_MiddleBoss_BigOcto.brain.root.ainb";
pub const BRAIN_NEW: &str = "AI/Enemy_C_BigOcto.brain.root.ainb";
pub const BB_TABLE: &str = "Component/Blackboard/BlackboardParamTable/Enemy_MiddleBoss_BigOcto.engine__component__BlackboardParamTable.bgyml";
pub const BB_TABLE_NEW: &str = "Component/Blackboard/BlackboardParamTable/Enemy_C_BigOcto.engine__component__BlackboardParamTable.bgyml";
pub const BB_INFO: &str = "Component/Blackboard/BlackboardInfo/Enemy_MiddleBoss_BigOcto.engine__component__BlackboardInfo.bgyml";
pub const BB_INFO_NEW: &str = "Component/Blackboard/BlackboardInfo/Enemy_C_BigOcto.engine__component__BlackboardInfo.bgyml";
pub const BSA: &str = "Component/BSAParam/Enemy_MiddleBoss_BigOcto.game__component__BSAParam.bgyml";
pub const BSA_NEW: &str = "Component/BSAParam/Enemy_C_BigOcto.game__component__BSAParam.bgyml";
pub const SRC_PERC: &str = "Component/PerceptionReceiverParam/Enemy_MiddleBoss_BigOcto.game__component__PerceptionReceiverParam.bgyml";

pub const ORBIT_RADIUS: f32 = 2.5;

const RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_BigOcto.json");

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

pub fn stage_with(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str], layers: &Layers) -> Res<Made> {
    if !classes.contains(&CLASS) {
        return Ok(Made::default());
    }
    let r: Recipe = parse(RECIPE).map_err(|e| E::Msg(format!("big octo recipe: {e}")))?;
    let r: Recipe = layers.resolve(&r).map_err(|e| E::Msg(e.to_string()))?;
    let (m, _notes): (Made, Vec<fa::Note>) = fa::stage_layers(rf, have, rst, &r, layers).map_err(|f| E::Msg(f.to_string()))?;
    Ok(m)
}

pub fn stage(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str]) -> Res<Made> {
    stage_with(rf, have, rst, classes, &Layers::default())
}

pub fn write(rf: &mut Rf, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str], layers: &Layers) -> Res<(usize, Vec<fa::StageRecord>)> {
    if !classes.contains(&CLASS) {
        return Ok((0, Vec::new()));
    }
    pk::write_staged_records(rf, pack, rst, "big octo copy: no size table", |rf, have, t| stage_with(rf, have, t, classes, layers))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::byml::{Byml as By, Node as Nd};
    use crate::rsizetable;
    use crate::sarc::{self, Entry};

    const SET_HOME: &str = "OneShotSetActorHomePosAndRot";
    const MUL_VEC: &str = "QueryMathMulF32AndVector3f";
    const USE_INTUITION: &str = "UseIntuition";
    const SIGHT_PARAM: &str = "SightParam";
    const DISCOVER_ANGLE: &str = "DiscoverAngle";
    const FULL_ANGLE: f32 = 180.0;

    fn game() -> Option<Rf> {
        let p: PB = PB::from(std::env::var_os("OOTRR_ROMFS")?);
        Rf::open(&p).ok()
    }

    #[test]
    fn big_octo_copy_offsets_home_position_and_uses_compact_orbit_and_passes_audit() {
        let Some(mut rf) = game() else {
            return;
        };
        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &|_| None, &rst, &[CLASS]).unwrap();
        assert!(m.grown.is_empty(), "unexpected grown vanilla files: {:?}", m.grown);
        let out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        let orig: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(BASE)).unwrap()).unwrap();
        for b in orig.iter().filter(|b| b.name != pk::actor_file(BASE)) {
            let got: &Entry = es.iter().find(|e| e.name == b.name).unwrap();
            assert_eq!(got.data, b.data, "{CLASS} mutated vanilla path {}", b.name);
        }
        assert!(es.iter().any(|e| e.name == pk::actor_file(CLASS)));
        let br: Ainb = Ainb::parse(&es.iter().find(|e| e.name == BRAIN_NEW).unwrap().data).unwrap();
        assert!(audit(&br).is_empty());
        assert_eq!(br.find_els(SET_HOME).len(), 2);
        let mul: usize = br.find_els(MUL_VEC)[0];
        let g: usize = br.find_in(mul, 2, "F32").unwrap();
        assert_eq!(br.input(2, g).unwrap().val, &ORBIT_RADIUS.to_le_bytes());
        let perc: By = By::parse(&es.iter().find(|e| e.name == pk::perception_file(CLASS)).unwrap().data).unwrap();
        assert_eq!(perc.root.get(USE_INTUITION), Some(&Nd::Bool(true)));
        assert_eq!(perc.root.get(SIGHT_PARAM).and_then(|s| s.get(DISCOVER_ANGLE)), Some(&Nd::F32(FULL_ANGLE)));
        let perc_file: String = pk::perception_file(CLASS);
        for p in [perc_file.as_str(), BRAIN_NEW, BB_TABLE_NEW, BB_INFO_NEW, BSA_NEW] {
            assert!(m.sizes.iter().any(|(k, _)| k == p), "missing size for {p}");
        }
        assert!(pk::sized(&mut rf, &mut rst, &m).unwrap() >= m.sizes.len());
        for (p, sz) in &m.sizes {
            assert_eq!(rst.get(p), Some(*sz), "missing rsize for {p}");
        }
    }
}
