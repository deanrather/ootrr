use crate::agony_stone::{FIRST, SECOND};
use crate::error::{Error as E, Res};
use crate::romfs::Romfs as Rf;
use crate::song_models::recolor;
use crate::staging::Out as Ot;
use crate::tex::repaint as rp;
use crate::zs;

pub const AMBER: [u8; 3] = [255, 176, 32];
const DIC: &[u8] = b"_DIC";
const BIT_AT: usize = 24;

fn bad(m: String) -> E {
    E::Msg(format!("progressive stone of agony: {m}"))
}

pub fn files(item: &str) -> [(String, String); 2] {
    [(format!("UI/Tex/Icon/{item}.bntx.zs"), item.to_string()), (format!("UI/Tex/IconSh/{item}_Sh.bntx.zs"), format!("{item}_Sh"))]
}

pub fn sources() -> Vec<String> {
    files(FIRST).into_iter().map(|f| f.0).collect()
}

pub fn size_peer(path: &str) -> Option<String> {
    files(SECOND).iter().zip(files(FIRST)).find(|(new, _)| new.0 == path).map(|(_, old)| old.0)
}

fn spot(b: &[u8], what: &[u8]) -> Option<usize> {
    let mut hits = (0..b.len().saturating_sub(what.len())).filter(|i| b[*i..].starts_with(what));
    match (hits.next(), hits.next()) {
        (Some(i), None) => Some(i),
        _ => None,
    }
}

fn entry(name: &str) -> Vec<u8> {
    let n: u16 = name.len() as u16;
    n.to_le_bytes().into_iter().chain(name.bytes()).chain([0]).collect()
}

pub fn retitle(b: &mut [u8], old: &str, new: &str) -> Res<()> {
    let at: usize = spot(b, &entry(old)).ok_or_else(|| bad(format!("the icon file does not name {old} once")))?;
    let dic: usize = b[at..].windows(DIC.len()).position(|w| w == DIC).map(|n| at + n).ok_or_else(|| bad(format!("the icon {old} has no name table")))?;
    let name: Vec<u8> = entry(new);
    let last: u8 = new.bytes().last().ok_or_else(|| bad("an icon needs a name".to_string()))?;
    if name.len() > dic - at {
        return Err(bad(format!("the icon name {new} does not fit the {} bytes of {old}", dic - at)));
    }
    b[at..dic].fill(0);
    b[at..at + name.len()].copy_from_slice(&name);
    b.get_mut(dic + BIT_AT..dic + BIT_AT + 4).ok_or_else(|| bad(format!("the name table of {old} is cut short")))?.copy_from_slice(&last.trailing_zeros().to_le_bytes());
    Ok(())
}

pub fn paint(raw: &[u8], old: &str, new: &str) -> Res<Vec<u8>> {
    let mut b: Vec<u8> = raw.to_vec();
    let shadow: bool = old != FIRST;
    if !shadow && rp::repaint(&mut b, &|px| recolor(px, AMBER))?.changed == 0 {
        return Err(bad(format!("the icon {old} could not be recoloured")));
    }
    retitle(&mut b, old, new)?;
    Ok(b)
}

pub fn stage(rf: &mut Rf) -> Res<Vec<Ot>> {
    let mut outs: Vec<Ot> = Vec::new();
    for ((from, old), (path, new)) in files(FIRST).into_iter().zip(files(SECOND)) {
        if rf.has(&path)? {
            return Err(bad(format!("the game already has {path}")));
        }
        let z: Vec<u8> = rf.read(&from)?;
        let b: Vec<u8> = paint(&rf.zs.decompress(&z)?, &old, &new)?;
        outs.push(Ot { path, old: 0, new: b.len(), z: zs::compress_raw(&b, zs::dict_of(&z))? });
    }
    Ok(outs)
}
