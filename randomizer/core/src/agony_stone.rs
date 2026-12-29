pub mod dad;
pub mod gem;
pub mod got;
pub mod icon;
pub mod mark;
pub mod mode;
pub mod spots;

#[cfg(test)]
mod proof;

use std::fs;
use std::path::{Path as P, PathBuf as PB};

use crate::error::{Error as E, Res};
use crate::logic_items::ItemId as II;
use crate::romfs::Romfs as Rf;
use crate::rsizetable::{self as rs, Rst, TABLE_PATH as TP};
use crate::settings::seed::SeedFile as Sf;
use crate::settings::Settings as St;
use crate::slice::data::{Data as D, Item as It};
use crate::slice::edit::Built as Bu;
use crate::slice::support::Plan as Pl;
use crate::staging::Out as Ot;
use crate::world::{LocId as LI, Placement as PM, World as WO};

pub const SETTING: &str = "progressive_stone_of_agony";
pub const NUM: u16 = 773;
pub const LABEL: &str = "Progressive Stone of Agony";
pub const TIP: &str = "Adds a second Stone of Agony (Echo Gem). The second one you find reacts near key items you have not collected yet. Talk to the cursed man in Kakariko's House of Skulltula to switch it to Gold Skulltulas and back. Untested in game.";
pub const ITEM: &str = "Stone of Agony";
pub const HOME: &str = "Kak 20 Gold Skulltula Reward";
pub const FAMILY: &str = "AgonyStone";
pub const FIRST: &str = "Item_AgonyStone";
pub const SECOND: &str = "Item_AgonyStone_02";
pub const TIERS: [&str; 2] = [FIRST, SECOND];
pub const FLAG: &str = "Ootrr_AgonyStone_2";
pub const MODE: &str = "Ootrr_AgonyMode_Treasure";
pub const FLAGS: [&str; 2] = [FLAG, MODE];
pub const NOTE: &str = "Progressive Stone of Agony: the first copy is the game's own Echo Gem, the second one is the Treasure Echo Gem, which reacts near uncollected key items. The cursed man in Kakariko's House of Skulltula switches it between key items and Gold Skulltulas when he has no reward for you. His lines about it are in English in every language. Not tested in the game yet.";
pub const SPAWN_NOTE: &str = "Treasure Echo Gem: this mod can give it, and no check of the seed holds it. Spawn Obj_AgonyStone_Treasure beside Link and walk into it. The seed's items are unchanged. Not tested in the game yet.";

pub fn read(s: &St, bad: &mut Vec<String>) -> bool {
    crate::slice::support::toggle(s, SETTING, bad)
}

pub fn on(s: &St) -> Res<bool> {
    Ok(s.flag(SETTING)?)
}

pub fn notes(on: bool) -> Vec<String> {
    if on { vec![NOTE.to_string()] } else { Vec::new() }
}

pub fn with(mut d: D, on: bool) -> D {
    if !on {
        return d;
    }
    let Some(i) = d.item_ix.get(ITEM).copied() else {
        return d;
    };
    let it: &mut It = &mut d.items[i];
    it.actor = Some(FIRST.to_string());
    it.tiers = TIERS.iter().map(|t| t.to_string()).collect();
    for t in TIERS {
        if !d.flow.accept.iter().any(|a| a == t) {
            d.flow.accept.push(t.to_string());
        }
    }
    for l in d.flow.locs.iter_mut().filter(|l| l.name == HOME) {
        l.supported = true;
    }
    d
}

pub fn pool(d: &D, w: &WO, p: &Pl, free: &[LI], base: &mut PM) -> Res<Vec<String>> {
    if !p.agony {
        return Ok(Vec::new());
    }
    let it: II = w.item(ITEM).ok_or_else(|| E::Msg(format!("{SETTING}: {ITEM} is not a logic item")))?;
    let l: LI = *crate::boss_souls::pool::spots(d, w, free, base)
        .first()
        .ok_or_else(|| E::Msg(format!("{SETTING}: the pool holds no junk item to turn into the second {ITEM}. Shuffle more checks")))?;
    base.put(l, it);
    Ok(vec![format!("{LABEL}: one junk item of the pool became another {ITEM}.")])
}

pub fn fit_actors(d: &D, on: bool, item: &str, want: usize, acts: &mut Vec<String>) {
    if !on || item != ITEM {
        return;
    }
    if acts.len() < want {
        crate::slice::chest_targets::adjust(d, item, (want - acts.len()) as isize, acts);
    }
    acts.truncate(want);
}

pub fn sources() -> Vec<String> {
    let mut out: Vec<String> = vec![crate::pickup_pack::pack_of(FIRST), crate::pickup_pack::pack_of(mark::BASE), crate::pickup_pack::pack_of(mark::BOARD_PACK), mark::MAPS.to_string(), crate::pot_slice::twin::logic::GRAPH.to_string()];
    out.extend(icon::sources());
    out.extend(mode::sources());
    out.extend(dad::sources());
    out
}

pub fn stage_last(rf: &mut Rf, d: &D, seed: &Sf, work: &P, p: &Pl, gem: bool) -> Res<(Vec<Ot>, Vec<String>)> {
    if !gem {
        return Ok((Vec::new(), Vec::new()));
    }
    crate::staging::with_staged(work, |have| {
        let (mut outs, t): (Vec<Ot>, mark::Tally) = mark::stage(rf, have, d, seed, &p.places)?;
        outs.extend(icon::stage(rf)?);
        outs.extend(mode::stage(rf, have)?);
        let mut said: Vec<String> = if p.agony { Vec::new() } else { vec![SPAWN_NOTE.to_string()] };
        said.push(t.note());
        Ok((outs, said))
    })
}

fn write_at(base: &P, path: &str, bytes: &[u8]) -> Res<()> {
    let dst: PB = path.split('/').fold(base.to_path_buf(), |a, x| a.join(x));
    if let Some(p) = dst.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(dst, bytes)?;
    Ok(())
}

pub fn after(seed: &Sf, romfs: &P, mut b: Bu, gem: bool) -> Res<Bu> {
    if !gem && !on(&seed.settings()?.settings)? {
        return Ok(b);
    }
    let mut rf: Rf = Rf::open(romfs)?;
    let base: PB = b.root.join("romfs");
    let outs: Vec<Ot> = crate::staging::with_staged(&base, |have| gem::credit(&mut rf, have, &base))?;
    if outs.is_empty() {
        return Ok(b);
    }
    let tp: PB = base.join(TP);
    let mut rst: Rst = if tp.is_file() { Rst::parse(&rf.zs.decompress(&fs::read(&tp)?)?)? } else { rs::load(&mut rf)? };
    let mut grown: usize = 0;
    for o in &outs {
        write_at(&base, &o.path, &o.z)?;
        grown += crate::staging::grow_out(&mut rf, &mut rst, o)?;
    }
    if let Some((o, _)) = crate::flow_extra::analyzed::worked(&mut rf, &base)? {
        write_at(&base, &o.path, &o.z)?;
        grown += crate::staging::grow_out(&mut rf, &mut rst, &o)?;
    }
    if grown > 0 {
        let z: Vec<u8> = crate::zs::compress_raw(&rst.write()?, None)?;
        write_at(&base, TP, &z)?;
    }
    b.counts.files += outs.len();
    Ok(b)
}
