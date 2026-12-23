use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::custom_enemies::readback as rb;
use crate::difficulty::hurt::{EXTERNAL, RATES};
use crate::difficulty::lottery::{find, Doc, Slot};
use crate::error::{Error as E, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Layers, Recipe};
use crate::modpack::Pack;
use crate::qol::edit_plain;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const BASE: &str = "Enemy_MiddleBoss_BigOcto";
pub const CLASS: &str = "Enemy_C_BigOcto";
pub const KIND: &str = CLASS;

pub const BRAIN: &str = "AI/Enemy_MiddleBoss_BigOcto.brain.root.ainb";
pub const BRAIN_NEW: &str = "AI/Enemy_C_BigOcto.brain.root.ainb";
pub const LAND_BATTLE: &str = "AI/Enemy_MiddleBoss_BigOcto_LandBattle.actionseq.root.ainb";
pub const LAND_BATTLE_NEW: &str = "AI/Enemy_C_BigOcto_LandBattle.actionseq.root.ainb";
pub const ACTION_SEQ: &str = "Game/BSA/ActionSeqContainer/Enemy_MiddleBoss_BigOcto_LandBattle.game__bsa__ActionSeqContainer.bgyml";
pub const ACTION_SEQ_NEW: &str = "Game/BSA/ActionSeqContainer/Enemy_C_BigOcto_LandBattle.game__bsa__ActionSeqContainer.bgyml";
pub const SCHEDULER: &str = "BSA/SchedulerParam/Enemy_MiddleBoss_BigOcto.game__bsa__SchedulerParam.bgyml";
pub const SCHEDULER_NEW: &str = "BSA/SchedulerParam/Enemy_C_BigOcto.game__bsa__SchedulerParam.bgyml";
pub const BB_TABLE: &str = "Component/Blackboard/BlackboardParamTable/Enemy_MiddleBoss_BigOcto.engine__component__BlackboardParamTable.bgyml";
pub const BB_TABLE_NEW: &str = "Component/Blackboard/BlackboardParamTable/Enemy_C_BigOcto.engine__component__BlackboardParamTable.bgyml";
pub const BB_INFO: &str = "Component/Blackboard/BlackboardInfo/Enemy_MiddleBoss_BigOcto.engine__component__BlackboardInfo.bgyml";
pub const BB_INFO_NEW: &str = "Component/Blackboard/BlackboardInfo/Enemy_C_BigOcto.engine__component__BlackboardInfo.bgyml";
pub const BSA: &str = "Component/BSAParam/Enemy_MiddleBoss_BigOcto.game__component__BSAParam.bgyml";
pub const BSA_NEW: &str = "Component/BSAParam/Enemy_C_BigOcto.game__component__BSAParam.bgyml";
pub const SRC_PERC: &str = "Component/PerceptionReceiverParam/Enemy_MiddleBoss_BigOcto.game__component__PerceptionReceiverParam.bgyml";
pub const DMG_PARAMS: &str = "Life/DamageParameters/Enemy_MiddleBoss_BigOcto.game__life__DamageParameters.bgyml";
pub const REACT_TABLE: &str = "System/CombinationDataTableData/game__life__ExternalDamageReactionTable_BigOcto.pp__CombinationDataTableData.bgyml";

const DMG_EXT_KEY: &str = "DamageCalculatorExtensionType";
const GRD_EXT_KEY: &str = "GuardCalculatorExtensionType";
const EXT_BIG_OCTO: u32 = 3_979_293_837;
const EXT_NONE: u32 = 3_069_107_721;
const HOOKSHOT_HASH: u32 = 3_010_012_571;
const ARROW_HASH: u32 = 1_499_870_550;
const HAMMER_HASH: u32 = 85_358_548;
const MIN_STUN_RATE: f32 = 0.5;
const INTERRUPT_BOOMERANG: u32 = 4_066_352_561;
const BYML_F32: u8 = 0xD2;
const BYML_U32: u8 = 0xD3;
const CELL_LIST: &str = "CellList";
const CELL_TYPE: &str = "game__life__ExternalDamageReactionTableCell";
const ACTION_VERB: &str = "ActionVerb";
const REACT_CELLS: [&str; 10] = [
    "Arrow___Moderate",
    "Arrow___None",
    "Arrow___Smash",
    "Arrow___Strong",
    "Arrow___Weak",
    "Hookshot___Moderate",
    "Hookshot___None",
    "Hookshot___Smash",
    "Hookshot___Strong",
    "Hookshot___Weak",
];

pub const ORBIT_RADIUS: f32 = 2.5;

const RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_BigOcto.json");

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

pub fn patch_damage_params(raw: &[u8]) -> Res<Vec<u8>> {
    let d: Doc = Doc::open(raw)?;
    let top: Vec<(String, Slot)> = d.map(d.root()?)?;
    let dmg_slot: Slot = find(&top, DMG_EXT_KEY).ok_or(E::Format("big octo fix: DamageParameters lacks DamageCalculatorExtensionType"))?;
    if dmg_slot.ty != BYML_U32 || (dmg_slot.val != EXT_BIG_OCTO && dmg_slot.val != EXT_NONE) {
        return Err(E::Format("big octo fix: unexpected DamageCalculatorExtensionType"));
    }
    let grd_slot: Slot = find(&top, GRD_EXT_KEY).ok_or(E::Format("big octo fix: DamageParameters lacks GuardCalculatorExtensionType"))?;
    if grd_slot.ty != BYML_U32 || grd_slot.val != EXT_BIG_OCTO {
        return Err(E::Format("big octo fix: unexpected GuardCalculatorExtensionType"));
    }
    let ext_dmg: Slot = find(&top, EXTERNAL).ok_or(E::Format("big octo fix: DamageParameters lacks ExternalDamageParameters"))?;
    let rates: Slot = find(&d.map(ext_dmg)?, RATES).ok_or(E::Format("big octo fix: DamageParameters lacks DamageRates"))?;
    let mut hook_at: Option<usize> = None;
    let mut arrow_at: Option<usize> = None;
    let mut seen_hammer: bool = false;
    for (h, s) in d.hash(rates)? {
        if h == HOOKSHOT_HASH && s.ty == BYML_F32 {
            hook_at = Some(s.at);
        } else if h == ARROW_HASH && s.ty == BYML_F32 {
            arrow_at = Some(s.at);
        } else if h == HAMMER_HASH && s.ty == BYML_F32 {
            seen_hammer = f32::from_bits(s.val) > 0.0;
        }
    }
    let (Some(hook_off), Some(arrow_off)) = (hook_at, arrow_at) else {
        return Err(E::Format("big octo fix: DamageRates missing Hookshot or Arrow rate"));
    };
    if !seen_hammer {
        return Err(E::Format("big octo fix: DamageRates missing positive Hammer rate"));
    }
    let mut out: Vec<u8> = raw.to_vec();
    out.get_mut(dmg_slot.at..dmg_slot.at + 4)
        .ok_or(E::Format("big octo fix: DamageParameters offset out of bounds"))?
        .copy_from_slice(&EXT_NONE.to_le_bytes());
    for at in [hook_off, arrow_off] {
        out.get_mut(at..at + 4)
            .ok_or(E::Format("big octo fix: DamageRates offset out of bounds"))?
            .copy_from_slice(&MIN_STUN_RATE.to_le_bytes());
    }
    Ok(out)
}

pub fn patch_reaction_table(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let cells: &mut Vec<(String, Nd)> = y
        .root
        .get_mut(CELL_LIST)
        .and_then(|n: &mut Nd| match n {
            Nd::Map(m) => Some(m),
            _ => None,
        })
        .ok_or(E::Format("big octo fix: reaction table lacks CellList"))?;
    for key in REACT_CELLS {
        if cells.iter().any(|(k, _)| k == key) {
            return Err(E::Format("big octo fix: reaction table already contains Hookshot or Arrow cell"));
        }
        let cell: Nd = Nd::Map(vec![
            ("$type".to_string(), Nd::Str(CELL_TYPE.to_string())),
            (ACTION_VERB.to_string(), Nd::U32(INTERRUPT_BOOMERANG)),
        ]);
        cells.push((key.to_string(), cell));
    }
    cells.sort_by(|a, b| a.0.cmp(&b.0));
    rb::byml(&y, E::Format("big octo fix: reaction table does not read back"))
}

pub fn stage_vanilla(rf: &mut Rf, more: &mut Vec<Out>) -> Res<()> {
    let pack_path: String = pk::pack_of(BASE);
    let (raw_pack, pid): (Vec<u8>, u32) = pk::current(rf, &|_| None, &pack_path)?;
    let mut es: Vec<Entry> = sarc::parse(&raw_pack)?;
    let dmg: &mut Entry = es.iter_mut().find(|e| e.name == DMG_PARAMS).ok_or(E::Format("big octo fix: vanilla pack lacks DamageParameters"))?;
    dmg.data = patch_damage_params(&dmg.data)?;
    let built: Vec<u8> = sarc::write(&es)?;
    let z: Vec<u8> = crate::zs::compress_raw(&built, Some(pid))?;
    more.push(Out { path: pack_path, z, old: raw_pack.len(), new: built.len() });
    more.push(edit_plain(rf, &|_| None, REACT_TABLE, patch_reaction_table)?);
    Ok(())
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
        for b in &orig {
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

    #[test]
    fn big_octo_vanilla_stage_patches_damage_params_and_reaction_table_cleanly() {
        let Some(mut rf) = game() else {
            return;
        };
        let mut outs: Vec<Out> = Vec::new();
        stage_vanilla(&mut rf, &mut outs).unwrap();
        assert_eq!(outs.len(), 2);
        let pack_out: &Out = outs.iter().find(|o| o.path == pk::pack_of(BASE)).unwrap();
        assert_eq!(pack_out.old, pack_out.new);
        let raw_pack: Vec<u8> = rf.zs.decompress(&pack_out.z).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw_pack).unwrap();
        let dmg: &[u8] = &es.iter().find(|e| e.name == DMG_PARAMS).unwrap().data;
        assert_eq!(patch_damage_params(dmg).unwrap(), dmg);
        let d: Doc = Doc::open(dmg).unwrap();
        let top: Vec<(String, Slot)> = d.map(d.root().unwrap()).unwrap();
        assert_eq!(find(&top, DMG_EXT_KEY).unwrap().val, EXT_NONE);
        assert_eq!(find(&top, GRD_EXT_KEY).unwrap().val, EXT_BIG_OCTO);
        let ext: Slot = find(&top, EXTERNAL).unwrap();
        let rates: Slot = find(&d.map(ext).unwrap(), RATES).unwrap();
        let map: Vec<(u32, Slot)> = d.hash(rates).unwrap();
        assert_eq!(f32::from_bits(map.iter().find(|(h, _)| *h == HOOKSHOT_HASH).unwrap().1.val), MIN_STUN_RATE);
        assert_eq!(f32::from_bits(map.iter().find(|(h, _)| *h == ARROW_HASH).unwrap().1.val), MIN_STUN_RATE);
        assert!(f32::from_bits(map.iter().find(|(h, _)| *h == HAMMER_HASH).unwrap().1.val) > 0.0);
        let react_out: &Out = outs.iter().find(|o| o.path == REACT_TABLE).unwrap();
        assert!(react_out.new > react_out.old);
        assert!(patch_reaction_table(&react_out.z).is_err());
        let y: By = By::parse(&react_out.z).unwrap();
        let cells: &Nd = y.root.get(CELL_LIST).unwrap();
        for key in REACT_CELLS {
            assert_eq!(cells.get(key).and_then(|c| c.get(ACTION_VERB)), Some(&Nd::U32(INTERRUPT_BOOMERANG)), "{key}");
        }
        assert!(cells.get("Bomb___Moderate").is_some());
    }
}
