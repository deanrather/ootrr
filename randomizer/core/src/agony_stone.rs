pub mod area;
pub mod asb;
pub mod gem;
pub mod glow;
pub mod got;
pub mod icon;
pub mod mark;
pub mod spots;
pub mod worn;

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
pub const TIP: &str = "The Stone of Agony (Echo Gem) comes in three steps. The second one you find is the Silver Echo Gem, which glows near any random item you have not collected. The third is the Golden Echo Gem, which pulses gold near key items. Untested in game.";
pub const ITEM: &str = "Stone of Agony";
pub const HOME: &str = "Kak 20 Gold Skulltula Reward";
pub const FAMILY: &str = "AgonyStone";
pub const FIRST: &str = "Item_AgonyStone";
pub const SECOND: &str = "Item_AgonyStone_02";
pub const THIRD: &str = "Item_AgonyStone_03";
pub const TIERS: [&str; 3] = [FIRST, SECOND, THIRD];
pub const FLAG: &str = "Ootrr_AgonyStone_2";
pub const FLAG_3: &str = "Ootrr_AgonyStone_3";
pub const FLAGS: [&str; 2] = [FLAG, FLAG_3];
pub const EXTRA: usize = TIERS.len() - 1;
pub const NOTE: &str = "Progressive Stone of Agony: the first copy is the Echo Gem, which senses Gold Skulltulas, the second is the Silver Echo Gem, which senses any random item you have not collected, and the third is the Golden Echo Gem, which also senses key items. Not tested in the game yet.";
pub const SPAWN_NOTE: &str = "Progressive Stone of Agony: this mod can give the Silver Echo Gem and the Golden Echo Gem, and no check of the seed holds them. Spawn Obj_AgonyStone_Silver or Obj_AgonyStone_Golden beside Link (actor spawn --type Obj_AgonyStone_Silver --ahead 2) and walk into it. Each gives its own gem and every gem below it. The seed's items are unchanged. Not tested in the game yet.";

pub fn read(s: &St, bad: &mut Vec<String>) -> bool {
    crate::slice::support::toggle(s, SETTING, bad)
}

pub fn on(s: &St) -> Res<bool> {
    Ok(s.flag(SETTING)?)
}

pub fn notes(on: bool) -> Vec<String> {
    if on { vec![NOTE.to_string()] } else { Vec::new() }
}

pub fn credits(item: &str) -> &'static [&'static str] {
    let all: &'static [&'static str] = &FLAGS;
    TIERS.iter().position(|t| *t == item).and_then(|n| all.get(..n)).unwrap_or(&[])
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
    let spots: Vec<LI> = crate::boss_souls::pool::spots(d, w, free, base);
    let took: &[LI] = spots.get(..EXTRA).ok_or_else(|| E::Msg(format!("{SETTING}: the pool holds no junk item to turn into the second {ITEM}. Shuffle more checks")))?;
    for l in took {
        base.put(*l, it);
    }
    Ok(vec![format!("{LABEL}: {EXTRA} junk items of the pool became {ITEM} copies.")])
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
    out.extend(area::sources());
    out.extend(glow::sources());
    out.extend(worn::sources());
    out
}

pub fn stage_last(rf: &mut Rf, work: &P, p: &Pl, gem: bool, d: &D, seed: &Sf, music: bool) -> Res<(Vec<Ot>, Vec<String>)> {
    if !gem {
        return Ok((Vec::new(), Vec::new()));
    }
    let (mut outs, mut said): (Vec<Ot>, Vec<String>) = crate::staging::with_staged(work, |have| {
        let (mut outs, t): (Vec<Ot>, mark::Tally) = mark::stage(rf, have)?;
        outs.extend(icon::stage(rf)?);
        let mut said: Vec<String> = if p.agony { Vec::new() } else { vec![SPAWN_NOTE.to_string()] };
        said.push(t.note());
        Ok((outs, said))
    })?;
    said.extend(area::stage(rf, &mut outs, work, d, seed, &p.places)?.notes());
    glow::stage(rf, &mut outs, work)?;
    worn::stage(rf, &mut outs, work, music)?;
    Ok((outs, said))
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
