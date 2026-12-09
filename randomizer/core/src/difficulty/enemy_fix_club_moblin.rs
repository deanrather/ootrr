use crate::byml::{Byml as By, Node as Nd};
use crate::error::{Error as E, Res};
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const KIND: &str = "Enemy_Moblin_Club";
pub const PACK: &str = "Pack/Actor/Enemy_Moblin_Club.pack.zs";
pub const PARAM: &str = "GameParameter/MoblinClubParam/Enemy_Moblin_Club.game__enemy__MoblinClubParam.bgyml";
pub const SIGHT: &str = "Component/PerceptionReceiverParam/Enemy_Moblin_Club.game__component__PerceptionReceiverParam.bgyml";
pub const LOST_KEY: &str = "LostTargetAngle";
pub const SIGHT_KEY: &str = "SightParam";
pub const DISCOVER_KEY: &str = "DiscoverAngle";
pub const LOST_ANGLE: f32 = 180.0;
pub const DISCOVER_ANGLE: f32 = 360.0;

pub fn patch_param(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    match y.root.get(LOST_KEY) {
        Some(Nd::F32(v)) if (*v - LOST_ANGLE).abs() <= f32::EPSILON => return Ok(raw.to_vec()),
        Some(Nd::F32(_)) => {}
        _ => return Err(E::Format("club moblin: MoblinClubParam has no float LostTargetAngle")),
    }
    if !y.root.set(LOST_KEY, Nd::F32(LOST_ANGLE)) {
        return Err(E::Format("club moblin: could not set LostTargetAngle"));
    }
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("club moblin: patched MoblinClubParam does not read back"));
    }
    Ok(out)
}

pub fn patch_sight(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: By = By::parse(raw)?;
    let s: &mut Nd = y.root.get_mut(SIGHT_KEY).ok_or(E::Format("club moblin: perception file has no SightParam"))?;
    match s.get(DISCOVER_KEY) {
        Some(Nd::F32(v)) if (*v - DISCOVER_ANGLE).abs() <= f32::EPSILON => return Ok(raw.to_vec()),
        Some(Nd::F32(_)) => {}
        _ => return Err(E::Format("club moblin: SightParam has no float DiscoverAngle")),
    }
    if !s.set(DISCOVER_KEY, Nd::F32(DISCOVER_ANGLE)) {
        return Err(E::Format("club moblin: could not set DiscoverAngle"));
    }
    let out: Vec<u8> = y.write()?;
    if By::parse(&out)?.root != y.root {
        return Err(E::Format("club moblin: patched PerceptionReceiverParam does not read back"));
    }
    Ok(out)
}

pub fn patch_entries(es: &mut [Entry]) -> Res<()> {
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
        return Err(E::Format("club moblin: Enemy_Moblin_Club pack is missing MoblinClubParam or PerceptionReceiverParam"));
    }
    Ok(())
}

pub fn stage_pack(rf: &mut Romfs, have: Have) -> Res<Out> {
    let raw: Vec<u8> = match have(PACK) {
        Some(b) => b,
        None => rf.read(PACK)?,
    };
    let old: Vec<u8> = rf.zs.decompress(&raw)?;
    let mut es: Vec<Entry> = sarc::parse(&old)?;
    patch_entries(&mut es)?;
    let new: Vec<u8> = sarc::write(&es)?;
    Ok(Out { path: PACK.to_string(), old: old.len(), new: new.len(), z: zs::compress_raw(&new, None)? })
}

pub fn maybe_stage(rf: &mut Romfs, have: Have, outs: &mut Vec<Out>, used: bool) -> Res<()> {
    if used && !outs.iter().any(|o| o.path == PACK) {
        outs.push(stage_pack(rf, have)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::romfs::Romfs as Rf;

    const BASIC_ATTACK: &str = "AI/MoblinClub.action.basicattack.module.ainb";
    const LAND_BATTLE: &str = "AI/Enemy_Moblin_Club_LandBattle.actionseq.root.ainb";

    fn game() -> Option<Rf> {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            eprintln!("OOTRR_ROMFS is not set: this game-file test is skipped");
            return None;
        };
        Some(Rf::open(std::path::Path::new(&root)).unwrap())
    }

    fn byml_bytes(root: Nd) -> Vec<u8> {
        By { root, version: 7, big: false }.write().unwrap()
    }

    #[test]
    fn patches_param_and_is_idempotent() {
        let raw: Vec<u8> = byml_bytes(Nd::Map(vec![(LOST_KEY.to_string(), Nd::F32(75.0))]));
        let one: Vec<u8> = patch_param(&raw).unwrap();
        let y: By = By::parse(&one).unwrap();
        assert_eq!(y.root.get(LOST_KEY), Some(&Nd::F32(LOST_ANGLE)));
        let two: Vec<u8> = patch_param(&one).unwrap();
        assert_eq!(two, one);
    }

    #[test]
    fn rejects_bad_param() {
        let missing: Vec<u8> = byml_bytes(Nd::Map(vec![("Other".to_string(), Nd::F32(1.0))]));
        assert!(patch_param(&missing).is_err());
        let wrong_ty: Vec<u8> = byml_bytes(Nd::Map(vec![(LOST_KEY.to_string(), Nd::I32(75))]));
        assert!(patch_param(&wrong_ty).is_err());
    }

    #[test]
    fn patches_sight_and_is_idempotent() {
        let sight: Nd = Nd::Map(vec![(DISCOVER_KEY.to_string(), Nd::F32(90.0))]);
        let raw: Vec<u8> = byml_bytes(Nd::Map(vec![(SIGHT_KEY.to_string(), sight)]));
        let one: Vec<u8> = patch_sight(&raw).unwrap();
        let y: By = By::parse(&one).unwrap();
        assert_eq!(y.root.get(SIGHT_KEY).and_then(|s| s.get(DISCOVER_KEY)), Some(&Nd::F32(DISCOVER_ANGLE)));
        let two: Vec<u8> = patch_sight(&one).unwrap();
        assert_eq!(two, one);
    }

    #[test]
    fn rejects_bad_sight() {
        let no_sight: Vec<u8> = byml_bytes(Nd::Map(vec![("Other".to_string(), Nd::Bool(true))]));
        assert!(patch_sight(&no_sight).is_err());
        let no_angle: Vec<u8> = byml_bytes(Nd::Map(vec![(SIGHT_KEY.to_string(), Nd::Map(vec![]))]));
        assert!(patch_sight(&no_angle).is_err());
    }

    #[test]
    fn stage_pack_patches_real_pack_and_audits_ainbs() {
        let Some(mut rf) = game() else {
            return;
        };
        let raw_pack: Vec<u8> = rf.read_zs(PACK).unwrap();
        let before: Vec<Entry> = sarc::parse(&raw_pack).unwrap();
        let bp: &Entry = before.iter().find(|e| e.name == PARAM).unwrap();
        let bs: &Entry = before.iter().find(|e| e.name == SIGHT).unwrap();
        assert_eq!(By::parse(&bp.data).unwrap().root.get(LOST_KEY), Some(&Nd::F32(75.0)));
        assert_eq!(By::parse(&bs.data).unwrap().root.get(SIGHT_KEY).and_then(|s| s.get(DISCOVER_KEY)), Some(&Nd::F32(90.0)));

        let out1: Out = stage_pack(&mut rf, &|_| None).unwrap();
        assert_eq!(out1.path, PACK);
        let after1: Vec<Entry> = sarc::parse(&rf.zs.decompress(&out1.z).unwrap()).unwrap();
        assert_eq!(after1.len(), before.len());

        let mut changed: Vec<String> = Vec::new();
        for (a, b) in before.iter().zip(after1.iter()) {
            assert_eq!(a.name, b.name);
            if a.data != b.data {
                assert_eq!(a.data.len(), b.data.len(), "inner file grew: {}", a.name);
                changed.push(a.name.clone());
            }
        }
        changed.sort();
        assert_eq!(changed, vec![SIGHT.to_string(), PARAM.to_string()]);

        let ap: &Entry = after1.iter().find(|e| e.name == PARAM).unwrap();
        let asg: &Entry = after1.iter().find(|e| e.name == SIGHT).unwrap();
        assert_eq!(By::parse(&ap.data).unwrap().root.get(LOST_KEY), Some(&Nd::F32(LOST_ANGLE)));
        assert_eq!(By::parse(&asg.data).unwrap().root.get(SIGHT_KEY).and_then(|s| s.get(DISCOVER_KEY)), Some(&Nd::F32(DISCOVER_ANGLE)));

        let out2: Out = stage_pack(&mut rf, &|p| (p == PACK).then(|| out1.z.clone())).unwrap();
        assert_eq!(out2.z, out1.z);

        let mut audited: usize = 0;
        for e in &after1 {
            if e.name.ends_with(".ainb") {
                if e.name == LAND_BATTLE {
                    assert!(Ainb::parse(&e.data).is_err());
                    continue;
                }
                let ab: Ainb = Ainb::parse(&e.data).unwrap();
                assert!(audit(&ab).is_empty(), "{}: {:?}", e.name, audit(&ab));
                assert_eq!(ab.write().unwrap(), e.data, "round-trip mismatch: {}", e.name);
                audited += 1;
            }
        }
        assert!(after1.iter().any(|e| e.name == BASIC_ATTACK));
        assert_eq!(audited, 9);
    }
}
