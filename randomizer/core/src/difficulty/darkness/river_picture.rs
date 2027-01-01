use std::collections::BTreeMap as BM;

use crate::bfres::{self, Mat};
use crate::error::{Error as E, Res};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::song_models::NAMES;
use crate::staging::Out;
use crate::tex::bntx::{Level, Tex};
use crate::tex::write::{self, Pic};

const MODEL_FILE: &str = "Model/Land_HrlField_SceneConnectProp_A.Land_HrlField_SceneConnectProp_A_01.bfres.zs";
const PICTURE_FILE: &str = "Tex/ETC_HrlField_SceneConnectBG_A_01_Emc.bntx.zs";
const MATERIAL: &str = "Mt_ETC_HrlField_SceneConnectBG_A_01";
const GLOW: &str = "ns_emission_intensity";
const GLOW_OFF: f32 = 0.0;
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 255.0];

fn bad(m: &str) -> E {
    E::Msg(format!("extra darkness Zora's River picture: {m}"))
}

pub fn sources() -> Vec<String> {
    [MODEL_FILE, PICTURE_FILE, NAMES].map(str::to_string).to_vec()
}

fn stop_glow(raw: &[u8], key: u64) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    let ms: Vec<Mat> = bfres::mats(&b)?;
    let at: usize = bfres::scalar(&ms, MATERIAL, key).ok_or_else(|| bad("the material has no glow"))?.at;
    bfres::write1(&mut b, at, GLOW_OFF)?;
    Ok(b)
}

fn blacken(raw: &[u8]) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    let (_, ls): (Tex, Vec<Level>) = write::levels(&b)?;
    let mips: Vec<Pic> = ls.iter().map(|l| Pic { w: l.w, h: l.h, px: vec![BLACK; l.w * l.h] }).collect();
    write::write(&mut b, &mips)?;
    Ok(b)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let keys: BM<String, u64> = bfres::keys(&rf.read_zs(NAMES)?)?;
    let key: u64 = *keys.get(GLOW).ok_or_else(|| bad("the shader names lack the glow"))?;
    Ok(vec![
        edit_zs(rf, have, MODEL_FILE, |raw| stop_glow(raw, key))?,
        edit_zs(rf, have, PICTURE_FILE, blacken)?,
    ])
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::difficulty::darkness;
    use crate::enemy_souls::Mode;
    use crate::rsizetable::Rst;
    use crate::tex::bntx;
    use crate::tex::image::Img;
    use crate::tex::surface;

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        dir.is_dir().then(|| Romfs::open(&dir).unwrap())
    }

    fn staged_at(rf: &mut Romfs, level: i64) -> Vec<Out> {
        let mut notes: Vec<String> = Vec::new();
        darkness::stage(rf, &none, "river-picture", level, Mode::Off, &mut notes).unwrap()
    }

    fn edited(rf: &mut Romfs, outs: &[Out], path: &str) -> (Vec<u8>, Vec<u8>) {
        let found: Vec<&Out> = outs.iter().filter(|o| o.path == path).collect();
        assert_eq!(found.len(), 1, "{path}");
        let was: Vec<u8> = rf.read_zs(path).unwrap();
        let now: Vec<u8> = rf.zs.decompress(&found[0].z).unwrap();
        assert_eq!((found[0].old, found[0].new), (was.len(), now.len()));
        assert_ne!(was, now);
        (was, now)
    }

    #[test]
    fn feat_river_picture_is_untouched_when_extra_darkness_is_off() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let outs: Vec<Out> = staged_at(&mut rf, 0);
        assert!(!outs.iter().any(|o| sources().contains(&o.path)));
    }

    #[test]
    fn feat_river_picture_is_black_and_only_the_glow_of_its_material_changes() {
        let Some(mut rf) = romfs() else {
            return;
        };
        for s in sources() {
            assert!(darkness::sources().contains(&s), "{s} is not a declared source");
        }
        let keys: BM<String, u64> = bfres::keys(&rf.read_zs(NAMES).unwrap()).unwrap();
        for level in [1, 10] {
            let outs: Vec<Out> = staged_at(&mut rf, level);
            let (was, now): (Vec<u8>, Vec<u8>) = edited(&mut rf, &outs, MODEL_FILE);
            let ms: Vec<Mat> = bfres::mats(&now).unwrap();
            assert_eq!(ms, bfres::mats(&was).unwrap());
            let at: usize = bfres::scalar(&ms, MATERIAL, keys["ns_emission_intensity"]).unwrap().at;
            assert_eq!(bfres::read1(&was, at).unwrap(), 5.0);
            assert_eq!(bfres::read1(&now, at).unwrap(), 0.0);
            assert_eq!(was.len(), now.len());
            assert!((0..was.len()).all(|i| (at..at + 4).contains(&i) || was[i] == now[i]));

            let (was, now): (Vec<u8>, Vec<u8>) = edited(&mut rf, &outs, PICTURE_FILE);
            let ts: Vec<Tex> = bntx::parse(&now).unwrap();
            assert_eq!(ts, bntx::parse(&was).unwrap());
            assert_eq!(ts.len(), 1);
            let (data, end): (usize, usize) = (ts[0].off, ts[0].off + ts[0].size);
            assert_eq!((&was[..data], &was[end..]), (&now[..data], &now[end..]));
            let (_, ls): (Tex, Vec<Level>) = write::levels(&now).unwrap();
            assert_eq!(ls.len(), 10);
            for l in ls {
                let mip: Tex = Tex { w: l.w, h: l.h, gobs: l.gobs, off: l.off, ..ts[0].clone() };
                let (old, new): (Img, Img) = (surface::decode(&was, &mip).unwrap(), surface::decode(&now, &mip).unwrap());
                assert!(old.px.chunks_exact(4).any(|c| c[..3].iter().any(|v| *v > 30)));
                assert!(new.px.chunks_exact(4).all(|c| c == [0, 0, 0, 255]));
            }
        }
    }

    #[test]
    fn feat_river_picture_keeps_room_in_the_size_table() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let mut t: Rst = crate::rsizetable::load(&mut rf).unwrap();
        for o in stage(&mut rf, &none).unwrap() {
            let before: u32 = t.get(&o.path).unwrap();
            crate::staging::grow_out(&mut rf, &mut t, &o).unwrap();
            assert_eq!(o.new, o.old);
            assert_eq!(t.get(&o.path), Some(before));
            assert!(before as usize > o.new);
        }
    }
}
