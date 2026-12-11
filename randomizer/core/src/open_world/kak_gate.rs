//! The Kakariko gate (the child's shutter to Death Mountain Trail) stays shut until the guard's flag
//! is set.
//!
//! The shutter (Obj_Kakariko_SwitchShutter_A_01_4aa2 in KakarikoVillage_Child_Static) opens through
//! its placement group, which follows `Npc_Hylia_Soldier_003_GateOpen` (set when Zelda's Letter is
//! shown to the guard, or at a new game with the open gate or Skip Zelda Meeting). But its logic
//! module only creates it while the Fire Stone quest is before `DeathMtTrailIn`, so a Fire Stone
//! quest moved on another way (Goron City through the Lost Woods shortcut, the Death Mountain Trail
//! from the crater side) deleted the shutter and opened the way without the letter.
//!
//! The shutter is now created while the quest is before that step OR the guard's flag is not set: a
//! closed gate stays closed whatever the quest does, and once the flag is set the game's own rule
//! applies again. Logic already keeps the child behind the gate until the letter (Kak Behind Gate).

use crate::ainb::Ainb;
use crate::error::{Error, Res};
use crate::gerudo_card::{bool_node, multi_node, rewire, AND, BOOL, CREATE, FALSE_OUT, OR, STEP_CHECK, TRUE_OUT};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const MODULE: &str = "Logic/KakarikoVillage_Child_OpenGate_Prefab_1fcc.logic.module.ainb";
pub const SHUTTER: &str = "Obj_Kakariko_SwitchShutter_A_01_4aa2";
pub const SHUTTER_NODE: &str = "ActorLogicAttackBootUpActor";
pub const FIRE: &str = "Work/Challenge/Get_StoneOfFire.game__challenge__Challenge.gyml";
pub const STEP: &str = "DeathMtTrailIn";
pub const GATE_OPEN: &str = crate::start_state::GATE_OPEN;
/// HoldChallengeCurrentStepCheckOrder outputs: IsAfter, IsBefore, IsEqual.
const IS_BEFORE: i16 = 1;

pub const NOTE: &str = "The Kakariko gate stays shut for the child until Zelda's Letter is shown to the guard (or the gate setting opens it), even when the Fire Stone quest moves on through Goron City first.";

fn shutter(a: &Ainb) -> Res<(usize, usize)> {
    let hits: Vec<usize> = a.find_els(SHUTTER_NODE).into_iter().filter(|&i| a.prop_str(i, "InstanceName") == Some(SHUTTER)).collect();
    let [i] = hits.as_slice() else {
        return Err(Error::Msg(format!("kakariko gate: expected one {SHUTTER} in {MODULE}, found {}, the game files differ", hits.len())));
    };
    let g: usize = a.find_in(*i, BOOL, CREATE).ok_or(Error::Format("kakariko gate: the shutter has no create input"))?;
    Ok((*i, g))
}

/// Creates the shutter while the Fire Stone quest is before Death Mountain Trail OR the gate flag
/// is false. Returns the new OR node.
pub fn patch(a: &mut Ainb) -> Res<usize> {
    let (i, g): (usize, usize) = shutter(a)?;
    let x = a.input(BOOL, g).ok_or(Error::Format("kakariko gate: the shutter has no create input"))?;
    let step: bool = x.src >= 0 && a.el_name(x.src as usize) == STEP_CHECK && a.in_str(x.src as usize, "ChallengeName") == Some(FIRE) && a.in_str(x.src as usize, "ChallengeStepName") == Some(STEP);
    if !step || x.plug != IS_BEFORE {
        return Err(Error::Format("kakariko gate: the shutter is no longer created by the Fire Stone quest step, the game files differ or the edit already ran"));
    }
    let src: usize = x.src as usize;
    let read: usize = bool_node(a, GATE_OPEN, "ootrr kakariko gate read")?;
    let shut: usize = multi_node(a, AND, "ootrr kakariko gate flag", &[(read, 0)])?;
    let gate: usize = multi_node(a, OR, "ootrr kakariko gate", &[(src, IS_BEFORE as u16), (shut, FALSE_OUT)])?;
    rewire(a, i, g, x.src, x.name, gate, TRUE_OUT)?;
    Ok(gate)
}

pub fn module_bytes(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    patch(&mut a)?;
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || !crate::ainb::audit(&back).is_empty() {
        return Err(Error::Format("kakariko gate: the patched module does not read back"));
    }
    Ok(out)
}

/// Stages the module edit (always on: with the gate open from a new game the flag is set, and the
/// game's own rule applies).
pub fn stage(rf: &mut Romfs, outs: &mut Vec<Out>, have: Have) -> Res<()> {
    super::fortress::merge_plain(rf, outs, have, MODULE, module_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gerudo_card::GET_BOOL;
    use std::path::PathBuf as PB;

    fn real() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Some(p)
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    /// The value of output `out` of element `el`, with the Fire Stone quest `before` Death Mountain
    /// Trail or not and the gate flag `open`.
    fn value(a: &Ainb, el: usize, out: i16, before: bool, open: bool) -> bool {
        let name: &str = a.el_name(el);
        if name == STEP_CHECK {
            return match out {
                0 => !before,
                1 => before,
                _ => false,
            };
        }
        if name == GET_BOOL {
            assert_eq!(a.in_str(el, "GameDataNameBool"), Some(GATE_OPEN));
            return open;
        }
        assert!(name == AND || name == OR, "{name}");
        let g: usize = a.find_in(el, BOOL, "BoolMulti").unwrap();
        let x = a.input(BOOL, g).unwrap();
        assert!(x.src <= -100);
        let start: usize = (-100 - i32::from(x.src)) as usize;
        let vals: Vec<bool> = (start..start + x.plug as usize)
            .map(|j| {
                let (e, o) = crate::door_open::multi_entry(a, j).unwrap();
                value(a, e as usize, o as i16, before, open)
            })
            .collect();
        let r: bool = if name == AND { vals.iter().all(|v| *v) } else { vals.iter().any(|v| *v) };
        if out == TRUE_OUT { r } else { !r }
    }

    fn created(a: &Ainb, before: bool, open: bool) -> bool {
        let (_, g) = shutter(a).unwrap();
        let x = a.input(BOOL, g).unwrap();
        value(a, x.src as usize, x.plug, before, open)
    }

    #[test]
    fn the_shutter_stays_until_the_gate_flag_is_set() {
        let Some(root) = real() else { return };
        let rf: Romfs = Romfs::open(&root).unwrap();
        let raw: Vec<u8> = rf.read(MODULE).unwrap();
        let old: Ainb = Ainb::parse(&raw).unwrap();
        // The game: the shutter goes once the quest reaches Death Mountain Trail, flag or not.
        assert!(created(&old, true, false) && !created(&old, false, false) && !created(&old, false, true));
        let out: Vec<u8> = module_bytes(&raw).unwrap();
        let a: Ainb = Ainb::parse(&out).unwrap();
        for before in [false, true] {
            assert!(created(&a, before, false), "closed gate, quest before {before}");
            assert_eq!(created(&a, before, true), before, "open gate keeps the game's rule");
        }
        assert!(module_bytes(&out).is_err(), "the edit ran twice");
    }
}
