use crate::byml::{Byml, Node};
use crate::error::{Error, Res};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const PACK: &str = "Pack/Actor/Enemy_Moblin_Club.pack.zs";
pub const PARAM: &str = "GameParameter/MoblinClubParam/Enemy_Moblin_Club.game__enemy__MoblinClubParam.bgyml";
pub const SIGHT: &str = "Component/PerceptionReceiverParam/Enemy_Moblin_Club.game__component__PerceptionReceiverParam.bgyml";
pub const CONE: &str = "LostTargetAngle";
pub const CONE_WAS: f32 = 75.0;
pub const CONE_NOW: f32 = 40.0;
pub const SIGHT_KEY: &str = "SightParam";
pub const ANGLE: &str = "DiscoverAngle";
pub const ANGLE_WAS: f32 = 90.0;
pub const ANGLE_NOW: f32 = 360.0;
pub const NOTE: &str = "The giant club Moblin sees and fights all the way round instead of only in a cone in front of him, so walking behind him no longer keeps you safe. Whether his body turns to follow you is not known yet. Experimental, untested in the game.";

fn number(n: &mut Node, k: &str, was: f32, now: f32, what: &str) -> Res<()> {
    if n.get(k) != Some(&Node::F32(was)) || !n.set(k, Node::F32(now)) {
        return Err(Error::Msg(format!("club moblin: the {what} has no {k} of {was}, the game files differ")));
    }
    Ok(())
}

fn same_size(raw: &[u8], out: Vec<u8>, what: &str) -> Res<Vec<u8>> {
    if out.len() != raw.len() {
        return Err(Error::Msg(format!("club moblin: the {what} file changed size")));
    }
    Ok(out)
}

pub fn patch_param(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    number(&mut y.root, CONE, CONE_WAS, CONE_NOW, "fight cone file")?;
    same_size(raw, y.write()?, "fight cone")
}

pub fn patch_sight(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let s: &mut Node = y.root.get_mut(SIGHT_KEY).ok_or(Error::Format("club moblin: the perception file has no sight"))?;
    number(s, ANGLE, ANGLE_WAS, ANGLE_NOW, "sight")?;
    same_size(raw, y.write()?, "sight")
}

pub fn patch_entries(es: &mut [Entry]) -> Res<usize> {
    let mut n: usize = 0;
    for e in es.iter_mut() {
        if e.name == PARAM {
            e.data = patch_param(&e.data)?;
            n += 1;
        } else if e.name == SIGHT {
            e.data = patch_sight(&e.data)?;
            n += 1;
        }
    }
    if n != 2 {
        return Err(Error::Format("club moblin: the pack is missing a file"));
    }
    Ok(n)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let z: Vec<u8> = match have(PACK) {
        Some(b) => b,
        None => rf.read(PACK)?,
    };
    let raw: Vec<u8> = rf.zs.decompress(&z)?;
    let mut es: Vec<Entry> = sarc::parse(&raw)?;
    patch_entries(&mut es)?;
    let out: Vec<u8> = sarc::write(&es)?;
    Ok(vec![Out { path: PACK.to_string(), old: raw.len(), new: out.len(), z: zs::compress_raw(&out, zs::dict_of(&z))? }])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Option<Romfs> {
        let p: std::path::PathBuf = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from)?;
        Romfs::open(&p).ok()
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn bad_files_are_refused() {
        assert!(patch_param(b"not a file").is_err());
        assert!(patch_sight(b"not a file").is_err());
        let y: Byml = Byml { root: Node::Map(vec![(CONE.to_string(), Node::F32(60.0))]), version: 7, big: false };
        assert!(patch_param(&y.write().unwrap()).is_err());
    }

    #[test]
    fn the_cone_widens_and_nothing_else_changes() {
        let y: Byml = Byml { root: Node::Map(vec![("GuardAngle".to_string(), Node::F32(100.0)), (CONE.to_string(), Node::F32(CONE_WAS))]), version: 7, big: false };
        let out: Vec<u8> = patch_param(&y.write().unwrap()).unwrap();
        let back: Byml = Byml::parse(&out).unwrap();
        assert_eq!(back.root.get(CONE), Some(&Node::F32(CONE_NOW)));
        assert_eq!(back.root.get("GuardAngle"), Some(&Node::F32(100.0)));
    }

    #[test]
    fn only_the_club_moblin_pack_changes_and_only_two_files_in_it() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let outs: Vec<Out> = stage(&mut rf, &none).unwrap();
        assert_eq!(outs.len(), 1);
        assert_eq!(outs[0].path, PACK);
        let was: Vec<Entry> = sarc::parse(&rf.read_zs(PACK).unwrap()).unwrap();
        let now: Vec<Entry> = sarc::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        assert_eq!(was.len(), now.len());
        let mut changed: Vec<String> = Vec::new();
        for (w, n) in was.iter().zip(&now) {
            assert_eq!(w.name, n.name);
            if w.data != n.data {
                changed.push(n.name.clone());
            }
        }
        changed.sort();
        let mut want: Vec<String> = vec![PARAM.to_string(), SIGHT.to_string()];
        want.sort();
        assert_eq!(changed, want);
        let p: Byml = Byml::parse(&sarc::get(&now, PARAM).unwrap().data).unwrap();
        assert_eq!(p.root.get(CONE), Some(&Node::F32(CONE_NOW)));
        let s: Byml = Byml::parse(&sarc::get(&now, SIGHT).unwrap().data).unwrap();
        assert_eq!(s.root.get(SIGHT_KEY).and_then(|x| x.get(ANGLE)), Some(&Node::F32(ANGLE_NOW)));
    }
}
