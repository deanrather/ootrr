use std::collections::BTreeMap as BM;

use crate::bfres::{self, Mat};
use crate::error::{Error as E, Res};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::song_models::NAMES;
use crate::staging::Out;

const GLOW: &str = "ns_emission_intensity";
const GLOW_DIM: f32 = 0.05;
const MODELS: [(&str, &[&str]); 4] = [
    (
        "Model/Player_Adult_Dark.Player_Adult_Dark.bfres.zs",
        &[
            "Mt_Angin",
            "Mt_Angin_Acs",
            "Mt_Angin_Acs_AlphaMask",
            "Mt_Boots",
            "Mt_Boots_Far",
            "Mt_Boots_Metal",
            "Mt_Eyebrow",
            "Mt_Eyelashes",
            "Mt_Face",
            "Mt_Face_SoftEdge",
            "Mt_Feather",
            "Mt_Glove",
            "Mt_Glove_Metal",
            "Mt_Hairs",
            "Mt_Hand",
            "Mt_Inner",
            "Mt_Leater_Upper",
            "Mt_Leather_Upper_Metal",
            "Mt_Teeth",
            "Mt_Vest",
        ],
    ),
    (
        "Model/Weapon_Sword_Master_Dark.Weapon_Sword_Master_Dark.bfres.zs",
        &["Mt_Weapon_Sword_Master_Dark", "Mt_Weapon_Sword_Master_Metal_Dark"],
    ),
    ("Model/Weapon_Shield_Hylian_Dark.Weapon_Shield_Hylian_Dark.bfres.zs", &["Mt_Weapon_Shield_Hylian_Dark"]),
    ("Model/Weapon_Sheath_Master_Dark.Weapon_Sheath_Master_Dark.bfres.zs", &["Mt_Weapon_Sheath_Master_Dark"]),
];

fn bad(m: &str) -> E {
    E::Msg(format!("extra darkness Dark Link: {m}"))
}

pub fn sources() -> Vec<String> {
    MODELS.iter().map(|(p, _)| p.to_string()).collect()
}

fn dim(raw: &[u8], names: &[&str], key: u64) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    let ms: Vec<Mat> = bfres::mats(&b)?;
    for n in names {
        let at: usize = bfres::scalar(&ms, n, key).ok_or_else(|| bad(&format!("the material {n} has no glow")))?.at;
        bfres::write1(&mut b, at, GLOW_DIM)?;
    }
    Ok(b)
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let keys: BM<String, u64> = bfres::keys(&rf.read_zs(NAMES)?)?;
    let key: u64 = *keys.get(GLOW).ok_or_else(|| bad("the shader names lack the glow"))?;
    MODELS.iter().map(|(p, names)| edit_zs(rf, have, p, |raw| dim(raw, names, key))).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::difficulty::darkness;
    use crate::enemy_souls::Mode;
    use crate::rsizetable::Rst;

    const EYES: [&str; 3] = ["Mt_Eye_Inner", "Mt_Eye_Outer", "Mt_Eyeshadow"];

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        dir.is_dir().then(|| Romfs::open(&dir).unwrap())
    }

    fn staged_at(rf: &mut Romfs, level: i64) -> Vec<Out> {
        let mut notes: Vec<String> = Vec::new();
        darkness::stage(rf, &none, "dark-link", level, Mode::Off, &mut notes).unwrap()
    }

    fn glow(b: &[u8], name: &str, key: u64) -> Option<f32> {
        let ms: Vec<Mat> = bfres::mats(b).unwrap();
        bfres::scalar(&ms, name, key).map(|p| bfres::read1(b, p.at).unwrap())
    }

    #[test]
    fn feat_dark_link_is_untouched_when_extra_darkness_is_off() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let outs: Vec<Out> = staged_at(&mut rf, 0);
        assert!(!outs.iter().any(|o| sources().contains(&o.path)));
    }

    #[test]
    fn feat_dark_link_glow_is_dimmed_on_his_body_and_gear_but_not_his_eyes() {
        let Some(mut rf) = romfs() else {
            return;
        };
        for s in sources() {
            assert!(darkness::sources().contains(&s), "{s} is not a declared source");
        }
        assert_eq!(MODELS.iter().map(|(_, names)| names.len()).sum::<usize>(), 24);
        let keys: BM<String, u64> = bfres::keys(&rf.read_zs(NAMES).unwrap()).unwrap();
        let key: u64 = keys[GLOW];
        for level in [1, 10] {
            let outs: Vec<Out> = staged_at(&mut rf, level);
            for (path, names) in MODELS {
                let found: Vec<&Out> = outs.iter().filter(|o| o.path == path).collect();
                assert_eq!(found.len(), 1, "{path}");
                let was: Vec<u8> = rf.read_zs(path).unwrap();
                let now: Vec<u8> = rf.zs.decompress(&found[0].z).unwrap();
                let ms: Vec<Mat> = bfres::mats(&was).unwrap();
                assert_eq!(ms, bfres::mats(&now).unwrap());
                let mut want: Vec<u8> = was.clone();
                for n in names {
                    assert_eq!(glow(&was, n, key), Some(1.0), "{n}");
                    assert_eq!(glow(&now, n, key), Some(0.05), "{n}");
                    let at: usize = bfres::scalar(&ms, n, key).unwrap().at;
                    want[at..at + 4].copy_from_slice(&0.05f32.to_le_bytes());
                }
                assert!(now == want, "{path} changed outside the listed glows");
                let left: Vec<&str> = ms.iter().map(|m| m.name.as_str()).filter(|n| !names.contains(n)).collect();
                if path == MODELS[0].0 {
                    assert_eq!(left.len(), EYES.len());
                    assert!(EYES.iter().all(|e| left.contains(e)));
                    assert_eq!(glow(&now, EYES[0], key), Some(20.0));
                    assert_eq!(glow(&now, EYES[1], key), Some(0.6));
                    assert_eq!(glow(&now, EYES[2], key), glow(&was, EYES[2], key));
                } else {
                    assert!(left.is_empty(), "{path}: {left:?}");
                }
            }
        }
    }

    #[test]
    fn feat_dark_link_edit_is_idempotent_and_keeps_room_in_the_size_table() {
        let Some(mut rf) = romfs() else {
            return;
        };
        let mut t: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let first: Vec<Out> = stage(&mut rf, &none).unwrap();
        let have = |p: &str| first.iter().find(|o| o.path == p).map(|o| o.z.clone());
        let second: Vec<Out> = stage(&mut rf, &have).unwrap();
        assert_eq!((first.len(), second.len()), (4, 4));
        for (a, b) in first.iter().zip(&second) {
            assert_eq!(a.path, b.path);
            assert!(rf.zs.decompress(&a.z).unwrap() == rf.zs.decompress(&b.z).unwrap(), "{}", a.path);
            let before: u32 = t.get(&a.path).unwrap();
            crate::staging::grow_out(&mut rf, &mut t, a).unwrap();
            assert_eq!(a.new, a.old);
            assert_eq!(t.get(&a.path), Some(before));
            assert!(before as usize > a.new);
        }
    }
}
