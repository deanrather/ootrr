use std::cmp::Reverse as Rv;
use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::Path as P;

use crate::byml::{Byml, Node};
use crate::compass_tracker::menu::compass_flag;
use crate::compass_tracker::pins::places::{in_boss_room, want, Actors, At, Want};
use crate::compass_tracker::plan::{CheckFlag as Cf, TrackedCheck as Tc};
use crate::error::Res;
use crate::flags::hash_name;
use crate::flair::{edit_zs, hud};
use crate::progression_places::progression;
use crate::romfs::Romfs;
use crate::settings::seed::SeedFile as Sf;
use crate::slice::data::Data;
use crate::slice::starts;
use crate::slice::support::Plan as Sp;
use crate::staging::Out;
use crate::world::World;

pub mod flags;
pub mod icons;
pub mod live;
pub mod places;
pub mod table;

pub use crate::entr::map_labels::PARAM as MAP_PARAM;
pub const WHO: &str = "compass pins";

#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub id: usize,
    pub loc: String,
    pub compass: String,
    pub flag: Cf,
    pub souls: Vec<String>,
    pub key: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub pin: usize,
    pub map: String,
    pub floor: Option<usize>,
    pub at: At,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub pins: Vec<Pin>,
    pub spots: Vec<Spot>,
    pub cut: Vec<(String, usize)>,
    pub boss: BS<String>,
    pub chests: BS<String>,
    pub moved: BS<String>,
    pub unplaced: BS<String>,
}

pub fn show_flag(pin: usize) -> String {
    format!("Ootrr_Pin_{pin:04}")
}

pub fn hide_flag(pin: usize) -> String {
    format!("Ootrr_PinHide_{pin:04}")
}

pub fn instance(s: &Spot) -> u64 {
    let name: String = format!("{}.{}", show_flag(s.pin), s.map);
    (u64::from(hash_name(&name)) << 32) | u64::from(hash_name(&format!("{name}.InstanceID")))
}

impl Plan {
    pub fn new(rf: &mut Romfs, d: &Data, seed: &Sf, p: &Sp, areas: &BM<&'static str, Vec<Tc>>) -> Res<Plan> {
        let y: Byml = rf.read_byml(MAP_PARAM)?;
        let maps: BM<&str, &Node> = table::maps(&y)?.iter().map(|(k, v)| (k.as_str(), v)).collect();
        let (chests, hearts): (BS<u64>, BM<String, Vec<(String, At)>>) = (table::chest_ids(&y)?, table::heart_spots(&y)?);
        let world: World = starts::rebuild(d, seed)?.0;
        let mut out: Plan = Plan::default();
        let mut found: Vec<(Pin, Want)> = Vec::new();
        for (area, v) in areas {
            let compass: String = compass_flag(area)?;
            for c in v {
                if in_boss_room(&world, &c.loc) {
                    out.boss.insert(c.loc.clone());
                    continue;
                }
                let Some(w) = want(d, &c.loc, &c.flag, area)? else {
                    out.moved.insert(c.loc.clone());
                    continue;
                };
                if !w.hashes.is_disjoint(&chests) {
                    out.chests.insert(c.loc.clone());
                    continue;
                }
                let key: bool = seed.placements.get(&c.loc).is_some_and(|i| progression(d, &p.places, i));
                found.push((Pin { id: found.len(), loc: c.loc.clone(), compass: compass.clone(), flag: c.flag.clone(), souls: c.souls.clone(), key }, w));
            }
        }
        let names: Vec<String> = maps.keys().map(|m| m.to_string()).collect();
        let actors: Actors = Actors::read(rf, &names, &found.iter().map(|x| &x.1).collect::<Vec<&Want>>())?;
        let mut by_map: BM<String, Vec<(usize, At)>> = BM::new();
        for (pin, w) in &found {
            let mut at: Vec<(String, At)> = actors.spots(w);
            if at.is_empty() {
                at = w.flags.iter().find_map(|f| hearts.get(f)).cloned().unwrap_or_default();
            }
            at.retain(|x| maps.contains_key(x.0.as_str()));
            if at.is_empty() {
                out.unplaced.insert(pin.loc.clone());
            }
            for (map, at) in at {
                by_map.entry(map).or_default().push((pin.id, at));
            }
        }
        for (map, mut v) in by_map {
            let node: &Node = maps[map.as_str()];
            v.sort_by_key(|(i, _)| (Rv(found[*i].0.key), *i));
            let room: usize = table::room(node);
            if v.len() > room {
                out.cut.push((map.clone(), v.len() - room));
                v.truncate(room);
            }
            out.spots.extend(v.into_iter().map(|(pin, at)| Spot { pin, map: map.clone(), floor: table::floor_of(node, at), at }));
        }
        let used: BS<usize> = out.spots.iter().map(|s| s.pin).collect();
        out.pins = found.into_iter().map(|x| x.0).filter(|x| used.contains(&x.id)).collect();
        Ok(out)
    }

    fn on(&self, floors: bool) -> BS<usize> {
        self.spots.iter().filter(|s| s.floor.is_some() == floors).map(|s| s.pin).collect()
    }

    pub fn shows(&self) -> impl Iterator<Item = &Pin> {
        let out: BS<usize> = self.on(false);
        self.pins.iter().filter(move |p| out.contains(&p.id))
    }

    pub fn hides(&self) -> impl Iterator<Item = &Pin> {
        let (ins, out): (BS<usize>, BS<usize>) = (self.on(true), self.on(false));
        self.pins.iter().filter(move |p| ins.contains(&p.id) || (out.contains(&p.id) && flags::formula(p).is_none()))
    }

    pub fn live(&self) -> BM<&str, Vec<&Pin>> {
        let by_id: BM<usize, &Pin> = self.pins.iter().map(|p| (p.id, p)).collect();
        let mut out: BM<&str, Vec<&Pin>> = BM::new();
        for s in self.spots.iter().filter(|s| s.floor.is_some()) {
            out.entry(s.map.as_str()).or_default().extend(by_id.get(&s.pin).copied());
        }
        out
    }

    pub fn stage(&self, rf: &mut Romfs, work: &P, outs: &mut Vec<Out>) -> Res<()> {
        if self.spots.is_empty() {
            return hud::stage_with(rf, work, outs, icons::clear);
        }
        let doors: Vec<u64> = table::door_ids(&rf.read_byml(MAP_PARAM)?)?;
        edit_zs(rf, work, outs, MAP_PARAM, |raw: &[u8]| table::patch(raw, self))?;
        edit_zs(rf, work, outs, crate::chest_slot::LIST, |raw: &[u8]| flags::patch(raw, self, &doors))?;
        hud::stage_with(rf, work, outs, icons::patch)
    }
}

#[cfg(test)]
pub(crate) mod tests;
