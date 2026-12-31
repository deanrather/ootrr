use super::{looks, Look};
use crate::error::{Error as E, Res};
use crate::key_colors::look::{mean, metal};
use crate::romfs::Romfs;
use crate::song_models::{rename, tex_file};
use crate::staging::Out;
use crate::tex::bntx::Tex;
use crate::tex::repaint;
use crate::tex::write::{levels, write, Pic};
use crate::zs;

pub fn model_file(project: &str, fmdb: &str) -> String {
    format!("Model/{project}.{fmdb}.bfres.zs")
}

pub fn attached(project: &str) -> String {
    format!("Model/{project}.anim.bfres.zs")
}

pub fn sources(l: &Look) -> Vec<String> {
    [model_file(l.kind.project, l.kind.fmdb)].into_iter().chain(l.textures().map(tex_file)).collect()
}

pub fn size_peer(path: &str) -> Option<String> {
    looks().find_map(|l| {
        let (k, project): (&super::Kind, String) = (l.kind, l.project());
        if path == model_file(&project, k.fmdb) {
            return Some(model_file(k.project, k.fmdb));
        }
        if path == attached(&project) {
            return Some(attached(k.project));
        }
        l.textures().find(|t| path == tex_file(&l.tex(t))).map(tex_file)
    })
}

fn named(b: &mut [u8], l: &Look, t: &str) -> Res<()> {
    if rename(b, t, &l.tex(t))? == 0 {
        return Err(E::Msg(format!("gold twins: a file of {} does not name {t}, the game files differ", l.kind.from)));
    }
    Ok(())
}

pub fn model(raw: &[u8], l: &Look) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    for t in l.textures() {
        named(&mut b, l, t)?;
    }
    Ok(b)
}

fn flat(b: &mut [u8], v: u8) -> Res<()> {
    let (_, ls): (Tex, Vec<_>) = levels(b)?;
    let mips: Vec<Pic> = ls.iter().map(|l| Pic { w: l.w, h: l.h, px: vec![[f32::from(v); 4]; l.w * l.h] }).collect();
    write(b, &mips)
}

pub fn texture(raw: &[u8], l: &Look, t: &str) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    let skin: &super::Skin = l.skin();
    match skin.greys.iter().find(|g| g.0 == t) {
        Some((_, v)) => flat(&mut b, *v)?,
        None => {
            let m: f32 = mean(&b)?;
            if repaint::repaint(&mut b, &|px| metal(px, skin.dye, m))?.changed == 0 {
                return Err(E::Msg(format!("gold twins: the texture {t} of {} could not be recoloured", l.kind.from)));
            }
        }
    }
    named(&mut b, l, t)?;
    Ok(b)
}

fn copy(rf: &mut Romfs, outs: &mut Vec<Out>, from: &str, to: String, f: impl Fn(&[u8]) -> Res<Vec<u8>>) -> Res<()> {
    if outs.iter().any(|o| o.path == to) {
        return Ok(());
    }
    if rf.has(&to)? {
        return Err(E::Msg(format!("gold twins: the game already ships {to}")));
    }
    let z: Vec<u8> = rf.read(from)?;
    let new: Vec<u8> = f(&rf.zs.decompress(&z)?)?;
    outs.push(Out { path: to, old: 0, new: new.len(), z: zs::compress_raw(&new, zs::dict_of(&z))? });
    Ok(())
}

pub fn stage(rf: &mut Romfs, outs: &mut Vec<Out>, looks: &[Look]) -> Res<()> {
    for l in looks {
        let (k, project): (&super::Kind, String) = (l.kind, l.project());
        copy(rf, outs, &model_file(k.project, k.fmdb), model_file(&project, k.fmdb), |b| model(b, l))?;
        for t in l.textures() {
            copy(rf, outs, &tex_file(t), tex_file(&l.tex(t)), |b| texture(b, l, t))?;
        }
        if rf.has(&attached(k.project))? {
            copy(rf, outs, &attached(k.project), attached(&project), |b| Ok(b.to_vec()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tex::{bntx, surface};

    fn real() -> Option<Romfs> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return None;
        }
        Some(Romfs::open(&p).unwrap())
    }

    #[test]
    fn feat_every_look_file_has_a_game_file_to_take_its_size_from() {
        for l in looks() {
            let k: &crate::pot_slice::twin::Kind = l.kind;
            assert_eq!(size_peer(&model_file(&l.project(), k.fmdb)), Some(model_file(k.project, k.fmdb)));
            assert_eq!(size_peer(&attached(&l.project())), Some(attached(k.project)));
            assert_eq!(size_peer(&model_file(k.project, k.fmdb)), None);
            for t in l.textures() {
                assert_eq!(size_peer(&tex_file(&l.tex(t))), Some(tex_file(t)));
            }
        }
    }

    #[test]
    fn feat_each_look_gets_a_model_that_reads_its_dyed_and_flat_textures() {
        let Some(mut rf) = real() else { return };
        let all: Vec<Look> = looks().collect();
        let mut outs: Vec<Out> = Vec::new();
        stage(&mut rf, &mut outs, &all).unwrap();
        let paths: std::collections::BTreeSet<&str> = outs.iter().map(|o| o.path.as_str()).collect();
        assert_eq!(paths.len(), outs.len(), "a file is written twice");
        for l in &all {
            let k: &crate::pot_slice::twin::Kind = l.kind;
            let m: &Out = outs.iter().find(|o| o.path == model_file(&l.project(), k.fmdb)).unwrap();
            let was: Vec<u8> = rf.read_zs(&model_file(k.project, k.fmdb)).unwrap();
            let now: Vec<u8> = rf.zs.decompress(&m.z).unwrap();
            assert_eq!(now.len(), was.len(), "{}", l.name());
            let has = |b: &[u8], s: &str| b.windows(s.len()).any(|w| w == s.as_bytes());
            for t in l.textures() {
                let name: String = l.tex(t);
                assert!(has(&now, &name) && !has(&now, t), "{} {t}", l.name());
                let o: &Out = outs.iter().find(|o| o.path == tex_file(&name)).unwrap();
                let old: Vec<u8> = rf.read_zs(&tex_file(t)).unwrap();
                let new: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
                assert_eq!(new.len(), old.len(), "{name}");
                let ts: Vec<bntx::Tex> = bntx::parse(&new).unwrap();
                assert_eq!(ts[0].name, name);
                let img: crate::tex::image::Img = surface::decode(&new, &ts[0]).unwrap();
                if let Some((_, v)) = l.skin().greys.iter().find(|g| g.0 == t) {
                    assert!(img.px.chunks_exact(4).all(|c| c[0].abs_diff(*v) <= 1), "{name} is {v} all over");
                    continue;
                }
                let mut sum: [u64; 3] = [0; 3];
                for c in img.px.chunks_exact(4) {
                    (0..3).for_each(|i| sum[i] += u64::from(c[i]));
                }
                let d: [u8; 3] = l.skin().dye;
                let order = |v: [u64; 3]| -> [usize; 3] {
                    let mut at: [usize; 3] = [0, 1, 2];
                    at.sort_by_key(|i| std::cmp::Reverse(v[*i]));
                    at
                };
                println!("{name}: {:?} for {d:?}", sum.map(|v| v / (img.px.len() as u64 / 4)));
                assert_eq!(order(sum), order(d.map(u64::from)), "{name} {sum:?} {d:?}");
            }
            assert_eq!(rf.has(&attached(k.project)).unwrap(), outs.iter().any(|o| o.path == attached(&l.project())), "{}", l.name());
        }
    }
}
