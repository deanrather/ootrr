use std::path::Path as P;

use ootrr_core::error::{Error, Res};
use ootrr_core::pack_audit::{audit, Finding};
use ootrr_core::romfs::Romfs;

pub fn run(a: &[String]) -> Res<()> {
    let [root, modf]: &[String; 2] = a.try_into().map_err(|_| Error::Format("usage: ootrr pack-audit <romfs_root> <mod_romfs>"))?;
    let m: &P = P::new(modf);
    if !m.is_dir() {
        return Err(Error::Msg(format!("the mod romfs folder {modf} does not exist")));
    }
    let mut rf: Romfs = Romfs::open(P::new(root))?;
    let findings: Vec<Finding> = audit(&mut rf, m)?;
    for f in &findings {
        println!("{}: {}: {}", f.kind, f.actor, f.detail);
    }
    println!("pack-audit: {} errors", findings.len());
    if findings.is_empty() { Ok(()) } else { Err(Error::Msg(format!("{} pack-audit errors", findings.len()))) }
}
