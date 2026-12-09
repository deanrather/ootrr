use crate::byml::Byml as By;
use crate::dungeon_grant::merge as mg;
use crate::enemy_souls::souls::flags as fl;
use crate::error::Res as R;
use crate::romfs::Romfs as Rf;
use crate::staging::Out as Ou;

pub fn add_flags(raw: &[u8]) -> R<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    crate::ap::saved::add_bools(&mut y, &fl(true))?;
    y.write()
}

pub fn stage(rf: &mut Rf, more: &mut Vec<Ou>, on: bool) -> R<()> {
    if !on {
        return Ok(());
    }
    mg(rf, more, crate::chest_slot::LIST, add_flags)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::byml::Node as N;

    fn rows(y: &By) -> Vec<N> {
        y.root.get("Data").and_then(|d| d.get("Bool")).and_then(N::as_arr).unwrap().to_vec()
    }

    #[test]
    fn enemy_souls_add_36_saved_flags_on_none_off_and_refuse_a_second_patch() {
        let r: PB = ootrr_game::test_romfs::path();
        if !r.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
            return;
        }
        let mut rf: Rf = Rf::open(&r).unwrap();
        let raw: Vec<u8> = rf.read_zs(crate::chest_slot::LIST).unwrap();
        let old: Vec<N> = rows(&By::parse(&raw).unwrap());
        let once: Vec<u8> = add_flags(&raw).unwrap();
        let new: Vec<N> = rows(&By::parse(&once).unwrap());
        assert_eq!(new.len(), old.len() + 36);
        assert_eq!(&new[..old.len()], &old[..]);
        let want: Vec<N> = fl(true).iter().map(|f| crate::ap::saved::row(f)).collect();
        assert_eq!(&new[old.len()..], &want[..]);
        assert!(add_flags(&once).is_err(), "a second patch adds the same flags again");
        let mut off: Vec<Ou> = Vec::new();
        stage(&mut rf, &mut off, false).unwrap();
        assert!(off.is_empty());
        let mut on: Vec<Ou> = Vec::new();
        stage(&mut rf, &mut on, true).unwrap();
        assert_eq!(on.len(), 1);
        let back: Vec<N> = rows(&By::parse(&rf.zs.decompress(&on[0].z).unwrap()).unwrap());
        assert_eq!(back.len() - old.len(), 36);
        eprintln!("flag list: {} saved Bools vanilla, {} with enemy souls on, {} off", old.len(), back.len(), old.len());
    }
}
