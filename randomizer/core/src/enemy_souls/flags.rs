use crate::byml::Byml;
use crate::dungeon_grant::merge;
use crate::enemy_souls::souls::flags;
use crate::error::Res;
use crate::romfs::Romfs;
use crate::staging::Out;

pub fn add_flags(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    crate::ap::saved::add_bools(&mut y, &flags(true))?;
    y.write()
}

pub fn stage(rf: &mut Romfs, more: &mut Vec<Out>, on: bool) -> Res<()> {
    if !on {
        return Ok(());
    }
    merge(rf, more, crate::chest_slot::LIST, add_flags)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::byml::Node;

    fn rows(y: &Byml) -> Vec<Node> {
        y.root.get("Data").and_then(|d| d.get("Bool")).and_then(Node::as_arr).unwrap().to_vec()
    }

    #[test]
    fn enemy_souls_add_36_saved_flags_on_none_off_and_refuse_a_second_patch() {
        let r: PB = ootrr_game::test_romfs::path();
        if !r.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let raw: Vec<u8> = rf.read_zs(crate::chest_slot::LIST).unwrap();
        let old: Vec<Node> = rows(&Byml::parse(&raw).unwrap());
        let once: Vec<u8> = add_flags(&raw).unwrap();
        let new: Vec<Node> = rows(&Byml::parse(&once).unwrap());
        assert_eq!(new.len(), old.len() + 36);
        assert_eq!(&new[..old.len()], &old[..]);
        let want: Vec<Node> = flags(true).iter().map(|f| crate::ap::saved::row(f)).collect();
        assert_eq!(&new[old.len()..], &want[..]);
        assert!(add_flags(&once).is_err(), "a second patch adds the same flags again");
        let mut off: Vec<Out> = Vec::new();
        stage(&mut rf, &mut off, false).unwrap();
        assert!(off.is_empty());
        let mut on: Vec<Out> = Vec::new();
        stage(&mut rf, &mut on, true).unwrap();
        assert_eq!(on.len(), 1);
        let back: Vec<Node> = rows(&Byml::parse(&rf.zs.decompress(&on[0].z).unwrap()).unwrap());
        assert_eq!(back.len() - old.len(), 36);
        eprintln!("flag list: {} saved Bools vanilla, {} with enemy souls on, {} off", old.len(), back.len(), old.len());
    }
}
