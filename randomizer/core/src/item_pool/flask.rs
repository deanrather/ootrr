use crate::byml::Node;
use crate::error::{Error as E, Res};
use crate::key_colors::look::{attached, mean, model_file};
use crate::pickup_pack::rows::VARIATION;
use crate::romfs::Romfs;
use crate::song_models::{rename, tex_file};
use crate::staging::Out;
use crate::tex::repaint::repaint;
use crate::tex::shift::{hue, lin, luma, srgb};
use crate::zs;

pub const ACTOR: &str = "OOTRR_Item_Refill_Blue";
pub const SHELF: &str = "Shop_Bottle_RedPotion";
pub const PROJECT: &str = "Item_FlaskCobalt";
pub const TINT: &str = "Item_BluFlaskCo_Color";
const BASE: &str = "Item_ShopPotion";
const BASE_TINT: &str = "Item_ShopPotion_Color";
const BASE_TEX: &str = "Mt_Item_ShopPotion_Alb";
const TEX: &str = "Mt_Item_BluFlaskCo_Alb";
const ENDS: [&str; 2] = [".0", ".1"];
const COBALT: [u8; 3] = [18, 48, 170];
const WARM: [f32; 4] = [7.0, 10.5, 56.0, 64.0];

fn bad(m: String) -> E {
    E::Msg(format!("cobalt flask: {m}"))
}

fn files() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![(model_file(BASE, BASE), model_file(PROJECT, BASE)), (attached(BASE), attached(PROJECT))];
    out.extend(ENDS.iter().map(|e| (tex_file(&format!("{BASE_TEX}{e}")), tex_file(&format!("{TEX}{e}")))));
    out
}

pub fn sources() -> Vec<String> {
    files().into_iter().map(|f| f.0).collect()
}

pub fn size_peer(path: &str) -> Option<String> {
    files().into_iter().find(|f| f.1 == path).map(|f| f.0)
}

pub fn repoint(r: &mut Node) -> Res<()> {
    let (from, to): (String, String) = (format!("/{BASE}/output/{BASE_TINT}.fmab"), format!("/{PROJECT}/output/{TINT}.fmab"));
    let list: &mut Vec<Node> = r.get_mut(VARIATION).and_then(Node::as_arr_mut).filter(|l| !l.is_empty()).ok_or_else(|| bad(format!("{SHELF} names no colours, the game files differ")))?;
    for v in list {
        let p: String = v.get("Fmab").and_then(Node::as_str).and_then(|p| p.strip_suffix(&from)).map(|p| format!("{p}{to}")).ok_or_else(|| bad(format!("{SHELF} does not take its colours from {from}, the game files differ")))?;
        v.set("Fmab", Node::Str(p));
    }
    Ok(())
}

fn ease(from: f32, to: f32, x: f32) -> f32 {
    let t: f32 = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn coat(px: [u8; 3], mid: f32) -> [u8; 3] {
    let old: [f32; 3] = lin(px);
    let turn: f32 = hue(old).0;
    let keep: f32 = ease(WARM[0], WARM[1], turn) * (1.0 - ease(WARM[2], WARM[3], turn));
    let light: f32 = luma(old) / mid;
    let new: [f32; 3] = lin(COBALT).map(|v| v * light);
    srgb([0, 1, 2].map(|k| new[k] * (1.0 - keep) + old[k] * keep))
}

fn swap(b: &mut [u8], from: &str, to: &str, what: &str) -> Res<()> {
    if rename(b, from, to)? == 0 {
        return Err(bad(format!("{what} does not name {from}, the game files differ")));
    }
    Ok(())
}

fn paint(b: &mut Vec<u8>, what: &str) -> Res<()> {
    let mid: f32 = mean(b)?;
    if repaint(b, &|px| coat(px, mid))?.changed == 0 {
        return Err(bad(format!("{what} could not be recoloured")));
    }
    Ok(())
}

pub fn make(rf: &mut Romfs) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = Vec::new();
    for (from, to) in files() {
        if rf.has(&to)? {
            return Err(bad(format!("the game already ships {to}")));
        }
        let z: Vec<u8> = rf.read(&from)?;
        let mut b: Vec<u8> = rf.zs.decompress(&z)?;
        if from.starts_with("Tex/") {
            paint(&mut b, &from)?;
        }
        swap(&mut b, BASE_TEX, TEX, &from)?;
        if from == attached(BASE) {
            swap(&mut b, BASE_TINT, TINT, &from)?;
        }
        outs.push(Out { path: to, old: 0, new: b.len(), z: zs::compress_raw(&b, zs::dict_of(&z))? });
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_the_coat_turns_the_paint_blue_and_leaves_the_clay_and_the_ladle() {
        for px in [[150, 40, 30], [30, 110, 50], [120, 165, 50]] {
            let c: [u8; 3] = coat(px, 0.1);
            assert!(c[2] > c[1] && c[1] > c[0], "{px:?} {c:?}");
        }
        for warm in [[190, 155, 105], [200, 150, 100]] {
            assert_eq!(coat(warm, 0.1), warm);
        }
    }

    #[test]
    fn bug_the_blue_flask_plays_its_own_colours_and_not_the_red_and_green_ones() {
        let row = |p: &str| -> Node { Node::Map(vec![(VARIATION.to_string(), Node::Arr(vec![Node::Map(vec![("Fmab".to_string(), Node::Str(p.to_string())), ("Frame".to_string(), Node::F32(1.0))])]))]) };
        let mut r: Node = row("Work/Model/Item/Item_ShopPotion/output/Item_ShopPotion_Color.fmab");
        repoint(&mut r).unwrap();
        assert_eq!(r, row("Work/Model/Item/Item_FlaskCobalt/output/Item_BluFlaskCo_Color.fmab"));
        assert!(repoint(&mut r).is_err() && repoint(&mut Node::Map(Vec::new())).is_err());
    }

    #[test]
    fn feat_every_flask_file_is_new_and_names_only_its_own_textures_and_colours() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let outs: Vec<Out> = make(&mut rf).unwrap();
        assert_eq!(outs.len(), 4);
        for o in &outs {
            let peer: String = size_peer(&o.path).unwrap();
            let (old, new): (Vec<u8>, Vec<u8>) = (rf.read_zs(&peer).unwrap(), rf.zs.decompress(&o.z).unwrap());
            let has = |n: &str| new.windows(n.len()).any(|w| w == n.as_bytes());
            assert_eq!((old.len(), new.len()), (new.len(), o.new), "{}", o.path);
            assert!(!rf.has(&o.path).unwrap() && old != new, "{}", o.path);
            assert!(has(TEX) && !has(BASE_TEX) && !has(BASE_TINT), "{}", o.path);
            assert_eq!(has(TINT), o.path == attached(PROJECT), "{}", o.path);
        }
        assert!(sources().iter().all(|s| rf.has(s).unwrap()));
    }
}
