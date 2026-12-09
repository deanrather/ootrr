use crate::ainb::{audit, Ainb};
use crate::error::{Error as E, Res};
use crate::qol::Have;
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const KIND: &str = "Enemy_Wallmaster";
pub const PACK: &str = "Pack/Actor/Enemy_Wallmaster.pack.zs";
pub const WAIT: &str = "AI/Wallmaster.brain.wait.module.ainb";
const ACTIVE_KEY: &str = "IsActive";

pub fn patch_wait(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let query: usize = a.find_els("QueryLogicGetBool").into_iter().find(|&i| a.in_str(i, "PlugName") == Some(ACTIVE_KEY)).ok_or(E::Format("wallmaster fix: Wait module has no QueryLogicGetBool(IsActive)"))?;
    let sel: usize = (0..a.els.len()).find(|&i| a.find_in(i, 1, "Input").and_then(|g| a.input(1, g)).is_some_and(|inp| inp.src == query as i16)).ok_or(E::Format("wallmaster fix: no Bool selector reads QueryLogicGetBool(IsActive)"))?;
    a.force_bool(sel, "Input", true)?;
    let errs: Vec<String> = audit(&a);
    if !errs.is_empty() {
        return Err(E::Msg(format!("wallmaster fix: Wait module failed audit: {}", errs.join("; "))));
    }
    a.write()
}

pub fn maybe_stage(rf: &mut Rf, have: Have, outs: &mut Vec<Out>, needed: bool) -> Res<()> {
    if !needed || outs.iter().any(|o| o.path == PACK) {
        return Ok(());
    }
    let z: Vec<u8> = match have(PACK) {
        Some(b) => b,
        None => rf.read(PACK)?,
    };
    let old: Vec<u8> = rf.zs.decompress(&z)?;
    let mut es: Vec<Entry> = sarc::parse(&old)?;
    let e: &mut Entry = es.iter_mut().find(|e| e.name == WAIT).ok_or(E::Format("wallmaster fix: pack has no Wait module"))?;
    e.data = patch_wait(&e.data)?;
    let new: Vec<u8> = sarc::write(&es)?;
    outs.push(Out { path: PACK.to_string(), old: old.len(), new: new.len(), z: zs::compress_raw(&new, zs::dict_of(&z))? });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;

    fn game() -> Option<Rf> {
        let p: PB = PB::from(std::env::var_os("OOTRR_ROMFS")?);
        Rf::open(&p).ok()
    }

    #[test]
    fn wallmaster_wait_patch_forces_is_active_and_passes_audit() {
        let Some(mut rf) = game() else {
            return;
        };
        let none: Have = &|_: &str| None;
        let mut outs: Vec<Out> = Vec::new();
        maybe_stage(&mut rf, none, &mut outs, true).unwrap();
        assert_eq!(outs.len(), 1);
        maybe_stage(&mut rf, none, &mut outs, true).unwrap();
        assert_eq!(outs.len(), 1);

        let raw: Vec<u8> = rf.zs.decompress(&outs[0].z).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        let e: &Entry = es.iter().find(|x| x.name == WAIT).unwrap();
        let a: Ainb = Ainb::parse(&e.data).unwrap();
        assert!(audit(&a).is_empty());
        let g: usize = a.find_in(0, 1, "Input").unwrap();
        let inp: crate::ainb::Input = a.input(1, g).unwrap();
        assert!(inp.src < 0);
        assert_eq!(inp.val, &[1, 0, 0, 0]);
    }

    #[test]
    fn a_pack_staged_earlier_is_read_as_the_compressed_pack_it_is() {
        let Some(mut rf) = game() else {
            return;
        };
        let staged: Vec<u8> = rf.read(PACK).unwrap();
        let have = |p: &str| -> Option<Vec<u8>> { (p == PACK).then(|| staged.clone()) };
        let mut outs: Vec<Out> = Vec::new();
        maybe_stage(&mut rf, &have, &mut outs, true).unwrap();
        assert_eq!(outs.len(), 1);
        assert_eq!(zs::dict_of(&outs[0].z), zs::dict_of(&staged));
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        assert!(es.iter().any(|e| e.name == WAIT));
    }
}
