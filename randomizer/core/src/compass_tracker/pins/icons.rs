use crate::compass_tracker::pins::WHO;
use crate::error::{Error as E, Res};
use crate::tex::bntx::{self, Tex};

pub const CHEST: &str = "MapIconTreasure_00";
pub const CHEST_SHADE: &str = "MapIconTreasureSh_00";

pub const SWAPS: [(&str, &str); 5] = [
    (CHEST, "MapIconDoor_02"),
    (CHEST_SHADE, "MapIconDoorSh_02"),
    (CHEST, "MapIconCollectHeartPieceCheck_00"),
    (CHEST_SHADE, "MapIconCollectHeartPieceCheckSh_00"),
    (CHEST, "MapIconCollectHeartPiece_00"),
];

pub const CLEAR_ASTC: [u8; 16] = [0xfc, 0xfd, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0];
pub const CLEAR_BC4: [u8; 8] = [0; 8];
pub const OPENED: [(&str, u32, &[u8]); 2] = [("MapIconTreasure_01", 0x2d06, &CLEAR_ASTC), ("MapIconTreasureSh_01", 0x1d01, &CLEAR_BC4)];

fn tex<'a>(ts: &'a [Tex], n: &str) -> Res<&'a Tex> {
    bntx::find(ts, n).ok_or_else(|| E::Msg(format!("{WHO}: the icon {n} is missing, the game files differ")))
}

pub fn clear(raw: &mut [u8]) -> Res<()> {
    let ts: Vec<Tex> = bntx::parse(raw)?;
    for (name, fmt, block) in OPENED {
        let t: &Tex = tex(&ts, name)?;
        if t.fmt != fmt || t.size % block.len() != 0 {
            return Err(E::Msg(format!("{WHO}: {name} is stored in another way, the game files differ")));
        }
        let px: &mut [u8] = raw.get_mut(t.off..t.off + t.size).ok_or_else(|| E::Msg(format!("{WHO}: the icon {name} leaves the file")))?;
        px.chunks_exact_mut(block.len()).for_each(|c| c.copy_from_slice(block));
    }
    Ok(())
}

pub fn patch(raw: &mut [u8]) -> Res<()> {
    let ts: Vec<Tex> = bntx::parse(raw)?;
    for (from, to) in SWAPS {
        let (a, b): (&Tex, &Tex) = (tex(&ts, from)?, tex(&ts, to)?);
        if (a.fmt, a.w, a.h, a.gobs, a.size, a.comp) != (b.fmt, b.w, b.h, b.gobs, b.size, b.comp) {
            return Err(E::Msg(format!("{WHO}: {from} and {to} are not laid out alike")));
        }
        if a.off + a.size > raw.len() || b.off + b.size > raw.len() {
            return Err(E::Msg(format!("{WHO}: the icon {to} leaves the file")));
        }
        raw.copy_within(a.off..a.off + a.size, b.off);
    }
    clear(raw)
}
