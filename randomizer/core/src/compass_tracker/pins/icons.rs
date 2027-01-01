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

pub fn patch(raw: &mut [u8]) -> Res<()> {
    let ts: Vec<Tex> = bntx::parse(raw)?;
    let tex = |n: &str| bntx::find(&ts, n).ok_or_else(|| E::Msg(format!("{WHO}: the icon {n} is missing, the game files differ")));
    for (from, to) in SWAPS {
        let (a, b): (&Tex, &Tex) = (tex(from)?, tex(to)?);
        if (a.fmt, a.w, a.h, a.gobs, a.size, a.comp) != (b.fmt, b.w, b.h, b.gobs, b.size, b.comp) {
            return Err(E::Msg(format!("{WHO}: {from} and {to} are not laid out alike")));
        }
        if a.off + a.size > raw.len() || b.off + b.size > raw.len() {
            return Err(E::Msg(format!("{WHO}: the icon {to} leaves the file")));
        }
        raw.copy_within(a.off..a.off + a.size, b.off);
    }
    Ok(())
}
