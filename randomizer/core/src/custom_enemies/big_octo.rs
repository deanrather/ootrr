use super::floormaster_mini::stem;
use crate::ainb::build::Spec;
use crate::ainb::{retitle, Ainb, Plug};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::custom_enemies::readback as rb;
use crate::difficulty::hurt::{EXTERNAL, RATES};
use crate::difficulty::lottery::{find, Doc, Slot};
use crate::error::{Error as E, Res};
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
const PERC_REF: &str = "PerceptionReceiverRef";
const BSA_REF: &str = "BSARef";
const BB_REF: &str = "BlackboardRef";
const USE_INTUITION: &str = "UseIntuition";
const SIGHT_PARAM: &str = "SightParam";
const DISCOVER_ANGLE: &str = "DiscoverAngle";
const INTUITION_PARAM: &str = "IntuitionParam";
const RANGE_KEY: &str = "Range";
const FULL_ANGLE: f32 = 180.0;
const INTUITION_RANGE: f32 = 4.0;

const BOOL_ARR: &str = "BlackboardParamBoolArray";
const BB_KEY: &str = "BBKey";
const INIT_VAL: &str = "InitVal";
const SKIP_KEYS: [&str; 2] = ["Enemy_MiddleBoss_BigOcto_BattleStartJump", "Enemy_MiddleBoss_BigOcto_BattleStartWait"];

const SET_F32: &str = "ExecuteBlackboardSetF32";
const MUL_VEC: &str = "QueryMathMulF32AndVector3f";
const ADD_VEC: &str = "QueryMathAddVector3f";
const SET_HOME: &str = "OneShotSetActorHomePosAndRot";
const REF_QUERY: &str = "QueryActorGetReferenceLinkDstActorInfo";
const MOVE_RADIUS_KEY: &str = "Enemy_MiddleBoss_BigOcto_MoveRadius";
const MATRIX_CLASS: &str = "const sead::Matrix33f";
const RAY_DIST: f32 = 10.0;

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

fn patch_perc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    y.root.set(USE_INTUITION, Nd::Bool(true));
    let Nd::Map(root) = &mut y.root else {
        return Err(E::Format("big octo fix: perception root is not a map"));
    };
    let sight: &mut Nd = root.iter_mut().find(|e| e.0 == SIGHT_PARAM).map(|e| &mut e.1).ok_or(E::Format("big octo fix: perception lacks SightParam"))?;
    sight.set(DISCOVER_ANGLE, Nd::F32(FULL_ANGLE));
    let intui: &mut Nd = root.iter_mut().find(|e| e.0 == INTUITION_PARAM).map(|e| &mut e.1).ok_or(E::Format("big octo fix: perception lacks IntuitionParam"))?;
    intui.set(RANGE_KEY, Nd::F32(INTUITION_RANGE));
    rb::byml(&y, E::Format("big octo fix: perception file does not read back"))
}

fn patch_blackboard(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let Nd::Map(root) = &mut y.root else {
        return Err(E::Format("big octo fix: blackboard root is not a map"));
    };
    let arr: &mut Nd = root.iter_mut().find(|e| e.0 == BOOL_ARR).map(|e| &mut e.1).ok_or(E::Format("big octo fix: blackboard lacks bool array"))?;
    let Nd::Arr(items) = arr else {
        return Err(E::Format("big octo fix: blackboard bool array is not an array"));
    };
    let mut hit: usize = 0;
    for item in items.iter_mut() {
        for key in SKIP_KEYS {
            if item.get(BB_KEY) == Some(&Nd::Str(key.to_string())) {
                item.set(INIT_VAL, Nd::Bool(true));
                hit += 1;
            }
        }
    }
    if hit != SKIP_KEYS.len() {
        return Err(E::Format("big octo fix: missing BattleStartJump or BattleStartWait key"));
    }
    rb::byml(&y, E::Format("big octo fix: blackboard does not read back"))
}

pub fn patch_brain(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let radius_setters: Vec<usize> = a
        .find_els(SET_F32)
        .into_iter()
        .filter(|&i| a.prop_str(i, "BlackboardKey") == Some(MOVE_RADIUS_KEY) && a.find_in(i, 2, "F32").and_then(|g| a.input(2, g)).is_some_and(|x| x.src < 0))
        .collect();
    let [radius_node] = radius_setters.as_slice() else {
        return Err(E::Format("big octo fix: brain lacks unique constant MoveRadius setter"));
    };
    a.force_f32(*radius_node, "F32", ORBIT_RADIUS)?;
    let muls: Vec<usize> = a.find_els(MUL_VEC);
    let [mul_node] = muls.as_slice() else {
        return Err(E::Format("big octo fix: brain lacks unique offset multiplier"));
    };
    a.force_f32(*mul_node, "F32", ORBIT_RADIUS)?;
    let adds: Vec<usize> = a.find_els(ADD_VEC);
    let [add_node] = adds.as_slice() else {
        return Err(E::Format("big octo fix: brain lacks unique offset adder"));
    };
    let refs: Vec<usize> = a.find_els(REF_QUERY);
    let [ref_node] = refs.as_slice() else {
        return Err(E::Format("big octo fix: brain lacks unique ReferenceStartPos query"));
    };
    let sel: usize = (0..a.els.len())
        .find(|&i| a.find_in(i, 1, "Input").and_then(|g| a.input(1, g)).is_some_and(|x| x.src == *ref_node as i16))
        .ok_or(E::Format("big octo fix: brain lacks ReferenceStartPos bool selector"))?;
    let false_branch: usize = a.params[sel]
        .group(2)
        .iter()
        .find(|p| a.pool.get(p.b) == Some("False"))
        .map(|p| p.a as usize)
        .ok_or(E::Format("big octo fix: bool selector lacks False branch"))?;
    let spec: Spec = Spec::node(SET_HOME, "ootrr big octo offset home")
        .prop(1, "ExecuteEveryFrame", vec![0; 4])
        .idle(1, "IsRayCastAndGround", 0u32.to_le_bytes().to_vec())
        .idle(2, "RayCastDist", RAY_DIST.to_le_bytes().to_vec())
        .linked(4, "Position", *add_node, 0)
        .idle_ptr("Rotation", MATRIX_CLASS);
    let set_home: usize = a.add_node(&spec)?;
    let empty: u32 = a.pool.add("");
    let pos: usize = a.params[false_branch].group(2).len();
    a.params[false_branch].add_plug(2, pos, Plug { a: set_home as u32, b: empty, extra: Vec::new() })?;
    retitle(&mut a, stem(BRAIN_NEW));
    rb::sound(&a, format_args!("big octo fix: brain failed audit: "), "; ")?;
    rb::graph(&a, rb::Keep::Ins, E::Format("big octo fix: brain does not read back"))
}

fn patch_bb_info(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let tables: &mut Vec<Nd> = y
        .root
        .get_mut("BlackboardParamTables")
        .and_then(|v: &mut Nd| v.as_arr_mut())
        .ok_or(E::Format("big octo fix: BlackboardInfo missing BlackboardParamTables"))?;
    let want: String = pk::work(BB_TABLE);
    let next: String = pk::work(BB_TABLE_NEW);
    let mut hit: usize = 0;
    for item in tables.iter_mut() {
        if item.as_str() == Some(want.as_str()) {
            *item = Nd::Str(next.clone());
            hit += 1;
        }
    }
    if hit != 1 {
        return Err(E::Msg(format!("big octo fix: BlackboardInfo does not reference {want} once")));
    }
    y.write()
}

fn patch_bsa(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let want: String = format!("Work/AI/Root/Enemy/{}.ain", stem(BRAIN));
    if y.root.get("BrainAinPath").and_then(Nd::as_str) != Some(want.as_str()) {
        return Err(E::Msg(format!("big octo fix: BSAParam BrainAinPath does not match {want}")));
    }
    y.root.set("BrainAinPath", Nd::Str(format!("Work/AI/Root/Enemy/{}.ain", stem(BRAIN_NEW))));
    y.write()
}

fn entry<'a>(base: &'a [Entry], path: &str) -> Res<&'a Entry> {
    base.iter().find(|e| e.name == path).ok_or_else(|| E::Msg(format!("big octo fix: pack lacks {path}")))
}

pub fn patch_damage_params(raw: &[u8]) -> Res<Vec<u8>> {
    let d: Doc = Doc::open(raw)?;
    let top: Vec<(String, Slot)> = d.map(d.root()?)?;
    let dmg_slot: Slot = find(&top, DMG_EXT_KEY).ok_or(E::Format("big octo fix: DamageParameters lacks DamageCalculatorExtensionType"))?;
    if dmg_slot.ty != BYML_U32 || (dmg_slot.val != EXT_BIG_OCTO && dmg_slot.val != EXT_NONE) {
        return Err(E::Format("big octo fix: unexpected DamageCalculatorExtensionType"));
    }
    let grd_slot: Slot = find(&top, GRD_EXT_KEY).ok_or(E::Format("big octo fix: DamageParameters lacks GuardCalculatorExtensionType"))?;
    if grd_slot.ty != BYML_U32 || (grd_slot.val != EXT_BIG_OCTO && grd_slot.val != EXT_NONE) {
        return Err(E::Format("big octo fix: unexpected GuardCalculatorExtensionType"));
    }
    let ext_dmg: Slot = find(&top, EXTERNAL).ok_or(E::Format("big octo fix: DamageParameters lacks ExternalDamageParameters"))?;
    let rates: Slot = find(&d.map(ext_dmg)?, RATES).ok_or(E::Format("big octo fix: DamageParameters lacks DamageRates"))?;
    let mut seen_hook: bool = false;
    let mut seen_arrow: bool = false;
    let mut seen_hammer: bool = false;
    for (h, s) in d.hash(rates)? {
        if h == HOOKSHOT_HASH && s.ty == BYML_F32 {
            seen_hook = f32::from_bits(s.val) > 0.0;
        } else if h == ARROW_HASH && s.ty == BYML_F32 {
            seen_arrow = f32::from_bits(s.val) > 0.0;
        } else if h == HAMMER_HASH && s.ty == BYML_F32 {
            seen_hammer = f32::from_bits(s.val) > 0.0;
        }
    }
    if !seen_hook || !seen_arrow || !seen_hammer {
        return Err(E::Format("big octo fix: DamageRates missing positive Hookshot, Arrow, or Hammer rate"));
    }
    let mut out: Vec<u8> = raw.to_vec();
    for at in [dmg_slot.at, grd_slot.at] {
        out.get_mut(at..at + 4)
            .ok_or(E::Format("big octo fix: DamageParameters offset out of bounds"))?
            .copy_from_slice(&EXT_NONE.to_le_bytes());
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

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(E::Msg(format!("big octo copy: the {from} pack already holds files named {class}")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    let dmg: &mut Entry = out.iter_mut().find(|e| e.name == DMG_PARAMS).ok_or(E::Format("big octo fix: pack lacks DamageParameters"))?;
    dmg.data = patch_damage_params(&dmg.data)?;
    out.push(Entry { name: BRAIN_NEW.to_string(), data: patch_brain(&entry(base, BRAIN)?.data)? });
    out.push(Entry { name: BB_TABLE_NEW.to_string(), data: patch_blackboard(&entry(base, BB_TABLE)?.data)? });
    out.push(Entry { name: BB_INFO_NEW.to_string(), data: patch_bb_info(&entry(base, BB_INFO)?.data)? });
    out.push(Entry { name: BSA_NEW.to_string(), data: patch_bsa(&entry(base, BSA)?.data)? });
    let dst_perc: String = pk::perception_file(class);
    out.push(Entry { name: dst_perc.clone(), data: patch_perc(&entry(base, SRC_PERC)?.data)? });
    out.push(Entry {
        name: pk::actor_file(class),
        data: pk::actor_param_with(
            from,
            &[(PERC_REF, format!("?{dst_perc}")), (BSA_REF, format!("?{BSA_NEW}")), (BB_REF, format!("?{BB_INFO_NEW}"))],
        )?,
    });
    Ok(out)
}

pub fn stage(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str]) -> Res<Made> {
    let mut m: Made = pk::stage_with(rf, have, rst, classes, base_of, build)?;
    for c in classes {
        let perc: String = pk::perception_file(c);
        pk::size_new(rf, have, rst, &mut m, BASE, c, &[&perc, BRAIN_NEW, BB_TABLE_NEW, BB_INFO_NEW, BSA_NEW])?;
    }
    Ok(m)
}

pub fn write(rf: &mut Rf, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    if classes.is_empty() {
        return Ok(0);
    }
    pk::write_staged(rf, pack, rst, "big octo copy: no size table", |rf, have, t| stage(rf, have, t, classes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;
    use crate::ainb::audit;
    use crate::rsizetable;
    use crate::sarc;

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
            if b.name == DMG_PARAMS {
                assert_eq!(got.data, patch_damage_params(&b.data).unwrap());
            } else {
                assert_eq!(got.data, b.data, "{CLASS} mutated vanilla path {}", b.name);
            }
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
        assert_eq!(find(&top, GRD_EXT_KEY).unwrap().val, EXT_NONE);
        let ext: Slot = find(&top, EXTERNAL).unwrap();
        let rates: Slot = find(&d.map(ext).unwrap(), RATES).unwrap();
        let map: Vec<(u32, Slot)> = d.hash(rates).unwrap();
        assert!(f32::from_bits(map.iter().find(|(h, _)| *h == HOOKSHOT_HASH).unwrap().1.val) > 0.0);
        assert!(f32::from_bits(map.iter().find(|(h, _)| *h == ARROW_HASH).unwrap().1.val) > 0.0);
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
