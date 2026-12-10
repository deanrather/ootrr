use crate::ainb::{audit, Ainb};
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::Rst;
use crate::sarc::Entry;
use crate::staging::Out;

pub const BASE: &str = "Enemy_SkullKid";
pub const CLASS: &str = "Enemy_C_SkullKid";
pub const KIND: &str = CLASS;

pub const BB_TABLE: &str = "Component/Blackboard/BlackboardParamTable/Enemy_SkullKid.engine__component__BlackboardParamTable.bgyml";
pub const BREAKING_UP: &str = "Game/BSA/ActionSeqContainer/Enemy_SkullKid_BreakingUp.game__bsa__ActionSeqContainer.bgyml";
pub const BRAIN_ROOT: &str = "AI/Enemy_SkullKid.brain.root.ainb";
pub const BRAIN_BATTLE: &str = "AI/SkullKid.brain.landbattle.module.ainb";
pub const BRAIN_DMG: &str = "AI/SkullKid.brain.returnfromdamage.module.ainb";

const FORCE_NOT_DISAPPEAR: &str = "SkullKid_IsForceNotDisappear";
const BOOL_ARR: &str = "BlackboardParamBoolArray";
const BB_KEY: &str = "BBKey";
const INIT_VAL: &str = "InitVal";
const SEQS_KEY: &str = "ActionSeqs";
const ACTION_VERB: &str = "ActionVerb";
const DISAPPEAR_ACTION: u32 = 3114405272;
const WAIT_ACTION: u32 = 3229853217;

const BATTLE_MODULE: &str = "SkullKid.brain.landbattle.module";
const LOST_SIGHT_PROP: &str = "LostSightOfEnemyBrainVerb";
const TERRITORY_PROP: &str = "TerritoryOutSideSetBrainVerb";
const VERB_SETTER: &str = "OneShotBSABrainVerbSetter";
const BRAIN_VERB_PROP: &str = "BrainVerb";
const DISAPPEAR_BRAIN: i32 = 39;
const BATTLE_BRAIN: i32 = 12;
const RETURN_BRAIN: i32 = 16;

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

fn patch_blackboard(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let Nd::Map(root) = &mut y.root else {
        return Err(E::Format("skull kid fix: blackboard root is not a map"));
    };
    let arr: &mut Nd = root.iter_mut().find(|e| e.0 == BOOL_ARR).map(|e| &mut e.1).ok_or(E::Format("skull kid fix: blackboard lacks bool array"))?;
    let Nd::Arr(items) = arr else {
        return Err(E::Format("skull kid fix: blackboard bool array is not an array"));
    };
    let mut hit: usize = 0;
    for item in items.iter_mut() {
        if item.get(BB_KEY) == Some(&Nd::Str(FORCE_NOT_DISAPPEAR.to_string())) {
            if item.get(INIT_VAL) != Some(&Nd::Bool(false)) {
                return Err(E::Format("skull kid fix: ForceNotDisappear InitVal is not false"));
            }
            item.set(INIT_VAL, Nd::Bool(true));
            hit += 1;
        }
    }
    if hit != 1 {
        return Err(E::Format("skull kid fix: ForceNotDisappear entry missing or duplicated"));
    }
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("skull kid fix: blackboard does not read back"));
    }
    Ok(out)
}

fn patch_breaking_up(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let Nd::Map(root) = &mut y.root else {
        return Err(E::Format("skull kid fix: BreakingUp root is not a map"));
    };
    let seqs: &mut Nd = root.iter_mut().find(|e| e.0 == SEQS_KEY).map(|e| &mut e.1).ok_or(E::Format("skull kid fix: BreakingUp lacks ActionSeqs"))?;
    let Nd::Arr(arr) = seqs else {
        return Err(E::Format("skull kid fix: BreakingUp ActionSeqs is not an array"));
    };
    let first: &mut Nd = arr.first_mut().ok_or(E::Format("skull kid fix: BreakingUp ActionSeqs is empty"))?;
    if first.get(ACTION_VERB) != Some(&Nd::U32(DISAPPEAR_ACTION)) {
        return Err(E::Format("skull kid fix: BreakingUp ActionVerb is not Disappear"));
    }
    first.set(ACTION_VERB, Nd::U32(WAIT_ACTION));
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("skull kid fix: BreakingUp does not read back"));
    }
    Ok(out)
}

fn patch_brain_root(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let mods: Vec<usize> = a.find_els(BATTLE_MODULE);
    let [i] = mods.as_slice() else {
        return Err(E::Format("skull kid fix: brain root lacks unique landbattle module"));
    };
    for prop in [LOST_SIGHT_PROP, TERRITORY_PROP] {
        if a.prop_s32(*i, prop) != Some(DISAPPEAR_BRAIN) {
            return Err(E::Msg(format!("skull kid fix: brain root {prop} is not {DISAPPEAR_BRAIN}")));
        }
        a.set_prop_s32(*i, prop, RETURN_BRAIN)?;
    }
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("skull kid fix: brain root failed audit: {}", errs.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params {
        return Err(E::Format("skull kid fix: brain root does not read back"));
    }
    Ok(out)
}

fn patch_brain_module(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let mut count: usize = 0;
    for i in a.find_els(VERB_SETTER) {
        if a.prop_s32(i, BRAIN_VERB_PROP) == Some(DISAPPEAR_BRAIN) {
            a.set_prop_s32(i, BRAIN_VERB_PROP, BATTLE_BRAIN)?;
            count += 1;
        }
    }
    if count == 0 {
        return Err(E::Format("skull kid fix: brain module has no disappear BrainVerb setter"));
    }
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("skull kid fix: brain module failed audit: {}", errs.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.params != a.params {
        return Err(E::Format("skull kid fix: brain module does not read back"));
    }
    Ok(out)
}

fn entry<'a>(out: &'a mut [Entry], path: &str) -> Res<&'a mut Entry> {
    out.iter_mut().find(|e| e.name == path).ok_or_else(|| E::Msg(format!("skull kid fix: pack lacks {path}")))
}

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(E::Msg(format!("skull kid copy: the {from} pack already holds files named {class}")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    let bb: &mut Entry = entry(&mut out, BB_TABLE)?;
    bb.data = patch_blackboard(&bb.data)?;
    let bu: &mut Entry = entry(&mut out, BREAKING_UP)?;
    bu.data = patch_breaking_up(&bu.data)?;
    let br: &mut Entry = entry(&mut out, BRAIN_ROOT)?;
    br.data = patch_brain_root(&br.data)?;
    for m in [BRAIN_BATTLE, BRAIN_DMG] {
        let e: &mut Entry = entry(&mut out, m)?;
        e.data = patch_brain_module(&e.data)?;
    }
    out.push(Entry { name: pk::actor_file(class), data: pk::actor_param(from)? });
    Ok(out)
}

pub fn stage(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    pk::stage_with(rf, have, rst, &[CLASS], base_of, build)
}

pub fn write(rf: &mut Rf, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    pk::write_with(rf, pack, rst, classes, base_of, build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sarc;
    use std::path::PathBuf as PB;

    fn game() -> Option<Rf> {
        let p: PB = PB::from(std::env::var_os("OOTRR_ROMFS")?);
        Rf::open(&p).ok()
    }

    #[test]
    fn skull_kid_copy_disables_all_disappear_triggers_and_passes_audit() {
        let Some(mut rf) = game() else {
            return;
        };
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(BASE)).unwrap()).unwrap();
        let made: Vec<Entry> = build(&es, BASE, CLASS).unwrap();
        assert!(made.iter().any(|e| e.name == pk::actor_file(CLASS)));
        let bb: By = By::parse(&made.iter().find(|e| e.name == BB_TABLE).unwrap().data).unwrap();
        let Some(Nd::Arr(items)) = bb.root.get(BOOL_ARR) else {
            panic!("missing bool array");
        };
        let row: &Nd = items.iter().find(|i| i.get(BB_KEY) == Some(&Nd::Str(FORCE_NOT_DISAPPEAR.to_string()))).unwrap();
        assert_eq!(row.get(INIT_VAL), Some(&Nd::Bool(true)));
        let bu: By = By::parse(&made.iter().find(|e| e.name == BREAKING_UP).unwrap().data).unwrap();
        let Some(Nd::Arr(seqs)) = bu.root.get(SEQS_KEY) else {
            panic!("missing ActionSeqs");
        };
        assert_eq!(seqs[0].get(ACTION_VERB), Some(&Nd::U32(WAIT_ACTION)));
        let br: Ainb = Ainb::parse(&made.iter().find(|e| e.name == BRAIN_ROOT).unwrap().data).unwrap();
        assert!(audit(&br).is_empty());
        let bm: usize = br.find_els(BATTLE_MODULE)[0];
        assert_eq!(br.prop_s32(bm, LOST_SIGHT_PROP), Some(RETURN_BRAIN));
        assert_eq!(br.prop_s32(bm, TERRITORY_PROP), Some(RETURN_BRAIN));
        for p in [BRAIN_BATTLE, BRAIN_DMG] {
            let a: Ainb = Ainb::parse(&made.iter().find(|e| e.name == p).unwrap().data).unwrap();
            assert!(audit(&a).is_empty(), "{p}");
            for i in a.find_els(VERB_SETTER) {
                assert_ne!(a.prop_s32(i, BRAIN_VERB_PROP), Some(DISAPPEAR_BRAIN), "{p} node {i}");
            }
        }
    }
}
