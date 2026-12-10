use std::fs;
use std::path::PathBuf as PB;

use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::{self, Rst};
use crate::sarc::Entry;
use crate::staging::Out;

pub const FLOCK_BASE: &str = "Enemy_Guay_Flock";
pub const FLOCK_CLASS: &str = "Enemy_C_GuayFlock";
pub const BOSS_BASE: &str = "Enemy_Guay_Boss";
pub const BOSS_CLASS: &str = "Enemy_C_GuayBoss";
pub const PAIRS: [(&str, &str); 2] = [(FLOCK_BASE, FLOCK_CLASS), (BOSS_BASE, BOSS_CLASS)];

pub const SRC_PERC: &str = "Component/PerceptionReceiverParam/Enemy_Guay_Flock.game__component__PerceptionReceiverParam.bgyml";
pub const LAND_BATTLE: &str = "Game/BSA/ActionSeqContainer/Enemy_Guay_Flock_LandBattle.game__bsa__ActionSeqContainer.bgyml";
pub const WANDER: &str = "Game/BSA/ActionSeqContainer/Enemy_Guay_Flock_Wander.game__bsa__ActionSeqContainer.bgyml";
pub const ATTACK_AIN: &str = "Work/AI/Root/Enemy/Enemy_Guay_TurnMoveAndAttack.actionseq.root.ain";
pub const WANDER_AIN: &str = "Work/AI/Root/Enemy/Enemy_Guay_Wander.actionseq.root.ain";
pub const NONE_COND: &str = "Work/BSA/ConditionContainer/None.game__bsa__ConditionContainer.gyml";
const PERC_REF: &str = "PerceptionReceiverRef";
const USE_SIGHT: &str = "UseSight";
const SEQS_KEY: &str = "ActionSeqs";
const AIN_KEY: &str = "AinPath";
const COND_KEY: &str = "ConditionsRef";

pub fn base_of(g: &str) -> Option<&'static str> {
    PAIRS.iter().find(|p| p.1 == g).map(|p| p.0)
}

pub fn placed(rf: &mut Rf, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[FLOCK_CLASS, BOSS_CLASS])
}

fn patch_perc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    if y.root.get(USE_SIGHT) != Some(&Nd::Bool(false)) {
        return Err(E::Format("guay fix: perception UseSight is not false, the game files differ"));
    }
    y.root.set(USE_SIGHT, Nd::Bool(true));
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("guay fix: perception file does not read back"));
    }
    Ok(out)
}

fn patch_container(raw: &[u8], ain: &str) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let Nd::Map(m) = &mut y.root else {
        return Err(E::Format("guay fix: ActionSeqContainer root is not a map"));
    };
    let seqs: &mut Nd = m.iter_mut().find(|e| e.0 == SEQS_KEY).map(|e| &mut e.1).ok_or(E::Format("guay fix: ActionSeqContainer lacks ActionSeqs"))?;
    let Nd::Arr(arr) = seqs else {
        return Err(E::Format("guay fix: ActionSeqs is not an array"));
    };
    if arr.is_empty() {
        return Err(E::Format("guay fix: ActionSeqs is empty"));
    }
    arr.truncate(1);
    arr[0].set(AIN_KEY, Nd::Str(ain.to_string()));
    arr[0].set(COND_KEY, Nd::Str(NONE_COND.to_string()));
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("guay fix: ActionSeqContainer does not read back"));
    }
    Ok(out)
}

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(E::Msg(format!("guay copy: the {from} pack already holds files named {class}")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    let lb: &mut Entry = out.iter_mut().find(|e| e.name == LAND_BATTLE).ok_or(E::Format("guay fix: pack lacks Flock LandBattle container"))?;
    lb.data = patch_container(&lb.data, ATTACK_AIN)?;
    let wd: &mut Entry = out.iter_mut().find(|e| e.name == WANDER).ok_or(E::Format("guay fix: pack lacks Flock Wander container"))?;
    wd.data = patch_container(&wd.data, WANDER_AIN)?;
    let sp: &Entry = base.iter().find(|e| e.name == SRC_PERC).ok_or(E::Format("guay fix: pack lacks Flock perception file"))?;
    let dst_perc: String = pk::perception_file(class);
    out.push(Entry { name: dst_perc.clone(), data: patch_perc(&sp.data)? });
    out.push(Entry { name: pk::actor_file(class), data: pk::actor_param_with(from, &[(PERC_REF, format!("?{dst_perc}"))])? });
    Ok(out)
}

pub fn stage(rf: &mut Rf, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str]) -> Res<Made> {
    let mut m: Made = pk::stage_with(rf, have, rst, classes, base_of, build)?;
    let parent: u32 = rst.get(SRC_PERC).ok_or(E::Format("guay copy: the perception file has no size table entry"))?;
    for c in classes {
        m.sizes.push((pk::perception_file(c), parent));
    }
    Ok(m)
}

pub fn write(rf: &mut Rf, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    if classes.is_empty() {
        return Ok(0);
    }
    let root: PB = pack.work.join("romfs");
    if rst.is_none() {
        *rst = Some(rsizetable::load(rf)?);
    }
    let t: &mut Rst = rst.as_mut().ok_or(E::Format("guay copy: no size table"))?;
    let have = |p: &str| -> Option<Vec<u8>> { fs::read(p.split('/').fold(root.clone(), |a, s| a.join(s))).ok() };
    let m: Made = stage(rf, &have, t, classes)?;
    for o in &m.outs {
        pack.write_romfs(&o.path, &o.z)?;
    }
    pk::sized(rf, t, &m)?;
    Ok(m.outs.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sarc;

    fn game() -> Option<Rf> {
        let p: PB = PB::from(std::env::var_os("OOTRR_ROMFS")?);
        Rf::open(&p).ok()
    }

    #[test]
    fn guay_flock_and_boss_copies_enable_sight_and_unconditional_combat_and_wander() {
        let Some(mut rf) = game() else {
            return;
        };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &|_| None, &rst, &[FLOCK_CLASS, BOSS_CLASS]).unwrap();
        for class in [FLOCK_CLASS, BOSS_CLASS] {
            let out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(class)).unwrap();
            let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
            let es: Vec<Entry> = sarc::parse(&raw).unwrap();
            assert!(es.iter().any(|e| e.name == pk::actor_file(class)));
            let p: &Entry = es.iter().find(|e| e.name == pk::perception_file(class)).unwrap();
            let py: By = By::parse(&p.data).unwrap();
            assert_eq!(py.root.get(USE_SIGHT), Some(&Nd::Bool(true)));
            for (path, ain) in [(LAND_BATTLE, ATTACK_AIN), (WANDER, WANDER_AIN)] {
                let c: &Entry = es.iter().find(|e| e.name == path).unwrap();
                let cy: By = By::parse(&c.data).unwrap();
                let Some(Nd::Arr(arr)) = cy.root.get(SEQS_KEY) else {
                    panic!("{class} {path}");
                };
                assert_eq!(arr.len(), 1);
                assert_eq!(arr[0].get(AIN_KEY), Some(&Nd::Str(ain.to_string())));
                assert_eq!(arr[0].get(COND_KEY), Some(&Nd::Str(NONE_COND.to_string())));
            }
            assert!(m.sizes.iter().any(|(k, _)| k == &pk::perception_file(class)));
        }
    }
}
