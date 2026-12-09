use crate::byml::{Byml as By, Node as Nd};
use crate::error::{Error as E, Res};
use crate::qol::Have;
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const WHITE: &str = "Enemy_Bubble_White";
pub const GREEN_BIG: &str = "Enemy_Bubble_Green_Big";
pub const BLUE: &str = "Enemy_Bubble_Blue";

const WHITE_PACK: &str = "Pack/Actor/Enemy_Bubble_White.pack.zs";
const WHITE_PERC: &str = "Component/PerceptionReceiverParam/Enemy_Bubble_White.game__component__PerceptionReceiverParam.bgyml";
const GREEN_BIG_PACK: &str = "Pack/Actor/Enemy_Bubble_Green_Big.pack.zs";
const GREEN_BIG_PERC: &str = "Component/PerceptionReceiverParam/Enemy_Bubble_Green_Big.game__component__PerceptionReceiverParam.bgyml";

const WHITE_DISCOVER_RANGE: f32 = 12.0;
const INTUITION_RANGE: f32 = 4.0;
const FULL_ANGLE: f32 = 180.0;

fn patch_white_perc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut by: By = By::parse(raw)?;
    let Nd::Map(ref mut root) = by.root else {
        return Err(E::Format("bubble fix: white perception root is not a map"));
    };
    let sight: &mut Nd = root.iter_mut().find(|e| e.0 == "SightParam").map(|e| &mut e.1).ok_or(E::Format("bubble fix: white perception has no SightParam"))?;
    sight.set("DiscoverHorizontalRange", Nd::F32(WHITE_DISCOVER_RANGE));
    let intui: &mut Nd = root.iter_mut().find(|e| e.0 == "IntuitionParam").map(|e| &mut e.1).ok_or(E::Format("bubble fix: white perception has no IntuitionParam"))?;
    intui.set("Range", Nd::F32(INTUITION_RANGE));
    by.write()
}

fn patch_green_big_perc(raw: &[u8]) -> Res<Vec<u8>> {
    let mut by: By = By::parse(raw)?;
    let Nd::Map(ref mut root) = by.root else {
        return Err(E::Format("bubble fix: green big perception root is not a map"));
    };
    let sight: &mut Nd = root.iter_mut().find(|e| e.0 == "SightParam").map(|e| &mut e.1).ok_or(E::Format("bubble fix: green big perception has no SightParam"))?;
    sight.set("DiscoverAngle", Nd::F32(FULL_ANGLE));
    let intui: &mut Nd = root.iter_mut().find(|e| e.0 == "IntuitionParam").map(|e| &mut e.1).ok_or(E::Format("bubble fix: green big perception has no IntuitionParam"))?;
    intui.set("Range", Nd::F32(INTUITION_RANGE));
    by.root.set("UseIntuition", Nd::Bool(true));
    by.write()
}

fn stage_one(rf: &mut Rf, have: Have, outs: &mut Vec<Out>, pack: &str, inner: &str, f: fn(&[u8]) -> Res<Vec<u8>>) -> Res<()> {
    if outs.iter().any(|o| o.path == pack) {
        return Ok(());
    }
    let old: Vec<u8> = match have(pack) {
        Some(b) => b,
        None => rf.read_zs(pack)?,
    };
    let mut es: Vec<Entry> = sarc::parse(&old)?;
    let e: &mut Entry = es.iter_mut().find(|e| e.name == inner).ok_or(E::Format("bubble fix: perception bgyml missing from pack"))?;
    e.data = f(&e.data)?;
    let new: Vec<u8> = sarc::write(&es)?;
    outs.push(Out { path: pack.to_string(), old: old.len(), new: new.len(), z: zs::compress_raw(&new, None)? });
    Ok(())
}

pub fn maybe_stage(rf: &mut Rf, have: Have, outs: &mut Vec<Out>, need_white: bool, need_green_big: bool) -> Res<()> {
    if need_white {
        stage_one(rf, have, outs, WHITE_PACK, WHITE_PERC, patch_white_perc)?;
    }
    if need_green_big {
        stage_one(rf, have, outs, GREEN_BIG_PACK, GREEN_BIG_PERC, patch_green_big_perc)?;
    }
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
    fn bubble_pack_patches_update_perception_and_are_idempotent() {
        let Some(mut rf) = game() else {
            return;
        };
        let none: Have = &|_: &str| None;
        let mut outs: Vec<Out> = Vec::new();
        maybe_stage(&mut rf, none, &mut outs, true, true).unwrap();
        assert_eq!(outs.len(), 2);
        maybe_stage(&mut rf, none, &mut outs, true, true).unwrap();
        assert_eq!(outs.len(), 2);

        let mut z: zs::Zs = zs::Zs::new();
        let w_raw: Vec<u8> = z.decompress(&outs[0].z).unwrap();
        let w_es: Vec<Entry> = sarc::parse(&w_raw).unwrap();
        let w_e: &Entry = w_es.iter().find(|e| e.name == WHITE_PERC).unwrap();
        let w_by: By = By::parse(&w_e.data).unwrap();
        assert_eq!(w_by.root.get("SightParam").and_then(|n| n.get("DiscoverHorizontalRange")), Some(&Nd::F32(WHITE_DISCOVER_RANGE)));
        assert_eq!(w_by.root.get("IntuitionParam").and_then(|n| n.get("Range")), Some(&Nd::F32(INTUITION_RANGE)));

        let g_raw: Vec<u8> = z.decompress(&outs[1].z).unwrap();
        let g_es: Vec<Entry> = sarc::parse(&g_raw).unwrap();
        let g_e: &Entry = g_es.iter().find(|e| e.name == GREEN_BIG_PERC).unwrap();
        let g_by: By = By::parse(&g_e.data).unwrap();
        assert_eq!(g_by.root.get("SightParam").and_then(|n| n.get("DiscoverAngle")), Some(&Nd::F32(FULL_ANGLE)));
        assert_eq!(g_by.root.get("IntuitionParam").and_then(|n| n.get("Range")), Some(&Nd::F32(INTUITION_RANGE)));
        assert_eq!(g_by.root.get("UseIntuition"), Some(&Nd::Bool(true)));
    }
}
