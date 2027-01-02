use std::cmp::Reverse as Rv;
use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::Path as P;

use crate::byml::{Byml, Node};
use crate::chest_slot as slot;
use crate::compass_tracker::menu::{area_flag, compass_flag, map_flag};
use crate::compass_tracker::pins::places::{base_of, folder, in_boss_room, want, Actors, At, Want};
use crate::compass_tracker::pins::table::Place;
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
    pub map_flag: String,
    pub flag: Cf,
    pub souls: Vec<String>,
    pub key: bool,
    pub chest: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub pin: usize,
    pub map: String,
    pub floor: Option<usize>,
    pub at: At,
    pub counted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Job<'a> {
    Hide(&'a Pin),
    Count(&'a Pin),
}

impl<'a> Job<'a> {
    pub fn pin(self) -> &'a Pin {
        match self {
            Job::Hide(p) | Job::Count(p) => p,
        }
    }

    pub fn name(self) -> String {
        match self {
            Job::Hide(p) => hide_flag(p.id),
            Job::Count(p) => count_flag(p.id),
        }
    }

    pub fn when_open(self) -> bool {
        matches!(self, Job::Count(_))
    }

    pub fn needs(self) -> Vec<&'a str> {
        let p: &'a Pin = self.pin();
        let map: Option<&'a str> = matches!(self, Job::Hide(_)).then_some(p.map_flag.as_str());
        std::iter::once(p.compass.as_str()).chain(map).chain(p.souls.iter().map(String::as_str)).collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub pins: Vec<Pin>,
    pub spots: Vec<Spot>,
    pub cut: Vec<(String, usize)>,
    pub boss: BS<String>,
    pub moved: BS<String>,
    pub unplaced: BS<String>,
}

pub fn show_flag(pin: usize) -> String {
    format!("Ootrr_Pin_{pin:04}")
}

pub fn hide_flag(pin: usize) -> String {
    format!("Ootrr_PinHide_{pin:04}")
}

pub fn count_flag(pin: usize) -> String {
    format!("Ootrr_PinCount_{pin:04}")
}

pub fn tally_flag(pin: usize, inside: bool) -> String {
    format!("Ootrr_{}_{pin:04}", if inside { "TallyIn" } else { "Tally" })
}

fn number(name: &str) -> u64 {
    (u64::from(hash_name(name)) << 32) | u64::from(hash_name(&format!("{name}.InstanceID")))
}

pub fn instance(s: &Spot) -> u64 {
    number(&format!("{}.{}", show_flag(s.pin), s.map))
}

pub fn tally_instance(s: &Spot) -> u64 {
    number(&format!("{}.{}", tally_flag(s.pin, s.floor.is_some()), s.map))
}

fn owned_by(at: &Place) -> Res<(String, String)> {
    let home: &str = folder(&at.0);
    Ok((area_flag(home, false)?, area_flag(home, true)?))
}

impl Plan {
    pub fn new(rf: &mut Romfs, d: &Data, seed: &Sf, p: &Sp, areas: &BM<&'static str, Vec<Tc>>) -> Res<Plan> {
        let y: Byml = rf.read_byml(MAP_PARAM)?;
        let maps: BM<&str, &Node> = table::maps(&y)?.iter().map(|(k, v)| (k.as_str(), v)).collect();
        let hearts: BM<String, Vec<(String, At)>> = table::heart_spots(&y)?;
        let mut chests: BM<u64, Vec<Place>> = BM::new();
        for (id, at) in table::chests(&y)?.into_iter().filter(|x| table::converted(&x.1.0)) {
            chests.entry(id).or_default().push(at);
        }
        let world: World = starts::rebuild(d, seed)?.0;
        let mut out: Plan = Plan::default();
        let mut found: Vec<(Pin, Want, Vec<Place>)> = Vec::new();
        for (area, v) in areas {
            let (compass, map): (String, String) = (compass_flag(area)?, map_flag(area)?);
            for c in v {
                if in_boss_room(&world, &c.loc) {
                    out.boss.insert(c.loc.clone());
                    continue;
                }
                let Some(w) = want(d, &c.loc, &c.flag, area)? else {
                    out.moved.insert(c.loc.clone());
                    continue;
                };
                let own: Vec<Place> = w.hashes.iter().filter_map(|h| chests.remove(h)).flatten().collect();
                let key: bool = seed.placements.get(&c.loc).is_some_and(|i| progression(d, &p.places, i));
                let (compass, map_flag): (String, String) = match own.first() {
                    Some(at) => owned_by(at)?,
                    None => (compass.clone(), map.clone()),
                };
                let pin: Pin = Pin { id: found.len(), loc: c.loc.clone(), compass, map_flag, flag: c.flag.clone(), souls: c.souls.clone(), key, chest: !own.is_empty() };
                found.push((pin, w, own));
            }
        }
        for (id, at) in chests {
            let (name, (compass, map_flag)): (String, (String, String)) = (slot::flag_name(id), owned_by(&at[0])?);
            let pin: Pin = Pin { id: found.len(), loc: name.clone(), compass, map_flag, flag: Cf::Bool(name), souls: Vec::new(), key: false, chest: true };
            found.push((pin, Want::default(), at));
        }
        let names: Vec<String> = maps.keys().map(|m| m.to_string()).collect();
        let actors: Actors = Actors::read(rf, &names, &found.iter().map(|x| &x.1).collect::<Vec<&Want>>())?;
        let mut by_map: BM<String, Vec<(usize, Option<usize>, At)>> = BM::new();
        for (pin, w, own) in &found {
            for (map, floor, at) in own {
                by_map.entry(map.clone()).or_default().push((pin.id, *floor, *at));
            }
            if pin.chest {
                continue;
            }
            let mut at: Vec<(String, At)> = actors.spots(w);
            if at.is_empty() {
                at = w.flags.iter().find_map(|f| hearts.get(f)).cloned().unwrap_or_default();
            }
            at.retain(|x| maps.contains_key(x.0.as_str()));
            if at.is_empty() {
                out.unplaced.insert(pin.loc.clone());
            }
            for (map, at) in at {
                let floor: Option<usize> = table::floor_of(maps[map.as_str()], at);
                by_map.entry(map).or_default().push((pin.id, floor, at));
            }
        }
        for (map, mut v) in by_map {
            let node: &Node = maps[map.as_str()];
            v.sort_by_key(|(i, _, _)| (Rv(found[*i].0.key), Rv(found[*i].0.chest), *i));
            let (room, tallies): (usize, usize) = (table::room(node), table::tallies(node));
            if v.len() > room {
                out.cut.push((map.clone(), v.len() - room));
                v.truncate(room);
            }
            out.spots.extend(v.into_iter().enumerate().map(|(i, (pin, floor, at))| Spot { pin, map: map.clone(), floor, at, counted: i < tallies }));
        }
        let used: BS<usize> = out.spots.iter().map(|s| s.pin).collect();
        out.pins = found.into_iter().map(|x| x.0).filter(|x| used.contains(&x.id)).collect();
        Ok(out)
    }

    fn with(&self, fits: impl Fn(&Spot) -> bool) -> impl Iterator<Item = &Pin> {
        let ids: BS<usize> = self.spots.iter().filter(|s| fits(s)).map(|s| s.pin).collect();
        self.pins.iter().filter(move |p| ids.contains(&p.id))
    }

    pub fn shows(&self) -> impl Iterator<Item = &Pin> {
        self.with(|s| s.floor.is_none())
    }

    pub fn tallied(&self) -> impl Iterator<Item = &Pin> {
        self.with(|s| s.floor.is_some() && s.counted)
    }

    pub fn hides(&self) -> impl Iterator<Item = &Pin> {
        self.with(|s| s.floor.is_some())
    }

    pub fn counts(&self) -> impl Iterator<Item = &Pin> {
        self.with(|s| s.floor.is_none() || s.counted).filter(|p| flags::formula(p).is_none())
    }

    pub fn jobs(&self) -> Vec<Job<'_>> {
        self.hides().map(Job::Hide).chain(self.counts().map(Job::Count)).collect()
    }

    pub fn live(&self) -> BM<String, Vec<Job<'_>>> {
        let hides: BM<usize, &Pin> = self.hides().map(|p| (p.id, p)).collect();
        let counts: BM<usize, &Pin> = self.counts().map(|p| (p.id, p)).collect();
        let mut out: BM<String, Vec<Job<'_>>> = BM::new();
        for s in &self.spots {
            let job: Option<Job<'_>> = if s.floor.is_some() { hides.get(&s.pin).map(|p| Job::Hide(p)) } else { counts.get(&s.pin).map(|p| Job::Count(p)) };
            let Some(job) = job else { continue };
            let all: &mut Vec<Job<'_>> = out.entry(base_of(&s.map)).or_default();
            if !all.contains(&job) {
                all.push(job);
            }
        }
        out
    }

    pub fn stage(&self, rf: &mut Romfs, work: &P, outs: &mut Vec<Out>) -> Res<()> {
        if self.spots.is_empty() {
            return hud::stage_with(rf, work, outs, icons::clear);
        }
        let doors: Vec<u64> = table::door_ids(&rf.read_byml(MAP_PARAM)?)?;
        edit_zs(rf, work, outs, MAP_PARAM, |raw: &[u8]| table::patch(raw, self))?;
        edit_zs(rf, work, outs, slot::LIST, |raw: &[u8]| flags::patch(raw, self, &doors))?;
        hud::stage_with(rf, work, outs, icons::patch)
    }
}

#[cfg(test)]
pub(crate) mod tests;
