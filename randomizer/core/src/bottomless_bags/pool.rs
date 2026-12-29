use std::cell::Cell;

use crate::bottomless_bags::SETTING;
use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::settings::seed::SeedFile;
use crate::settings::Settings;
use crate::slice::data::Data;
use crate::slice::support::Plan;
use crate::start_items::give::Kit;
use crate::world::{LocId, Placement, World};

pub const LOGIC: &str = "bottomless_bags";
pub const NAME: &str = "Bottomless Bags";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tier {
    pub flag: &'static str,
    pub seen: &'static str,
    pub item: &'static str,
    pub family: Option<&'static str>,
    pub apart: Option<(&'static str, &'static str)>,
}

impl Tier {
    pub fn item(&self, separate: bool) -> &'static str {
        self.apart.filter(|_| separate).map_or(self.item, |a| a.0)
    }

    pub fn family(&self, separate: bool) -> Option<&'static str> {
        self.apart.filter(|_| separate).map(|a| a.1).or(self.family)
    }

    pub fn copies(&self, separate: bool) -> Res<usize> {
        self.family(separate).map_or(Ok(1), |f| Ok(crate::progressive::tiers(f)?.len()))
    }
}

pub const TIERS: [Tier; 6] = [
    Tier { flag: "OOTRR_Bottomless_Quiver", seen: "OOTRR_LargestBag_Quiver", item: crate::separate_bags::BOW, family: Some("Bow"), apart: Some((crate::separate_bags::QUIVER, crate::separate_bags::QUIVER_FAMILY)) },
    Tier { flag: "OOTRR_Bottomless_SeedBag", seen: "OOTRR_LargestBag_SeedBag", item: crate::separate_bags::SLINGSHOT, family: Some("Slingshot"), apart: Some((crate::separate_bags::SEED_BAG, crate::separate_bags::SEED_BAG_FAMILY)) },
    Tier { flag: "OOTRR_Bottomless_BombBag", seen: "OOTRR_LargestBag_BombBag", item: "Bomb Bag", family: Some("BombBag"), apart: None },
    Tier { flag: "OOTRR_Bottomless_StickBag", seen: "OOTRR_LargestBag_StickBag", item: "Deku Stick Capacity", family: Some("StickBag"), apart: None },
    Tier { flag: "OOTRR_Bottomless_NutBag", seen: "OOTRR_LargestBag_NutBag", item: "Deku Nut Capacity", family: Some("NutBag"), apart: None },
    Tier { flag: "OOTRR_Bottomless_BombchuBag", seen: "OOTRR_LargestBag_BombchuBag", item: crate::bombchu_bag::ITEM, family: None, apart: None },
];

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
}

pub struct Scope(bool);

impl Drop for Scope {
    fn drop(&mut self) {
        ON.with(|s| s.set(self.0));
    }
}

pub fn enter(on: bool) -> Scope {
    Scope(ON.with(|s| s.replace(on)))
}

pub fn enter_seed(seed: &SeedFile) -> Res<Scope> {
    Ok(enter(seed.settings()?.settings.flag(SETTING)?))
}

pub fn read(s: &Settings, bad: &mut Vec<String>) -> bool {
    crate::slice::support::toggle(s, SETTING, bad)
}

pub fn of_family(family: &str) -> Option<&'static Tier> {
    TIERS.iter().find(|t| t.family == Some(family) || t.apart.is_some_and(|a| a.1 == family))
}

pub fn sale_flag(family: &str) -> Option<&'static str> {
    let t: Option<&'static Tier> = of_family(family).or_else(|| TIERS.iter().find(|t| t.family.is_none() && t.item == family));
    t.filter(|_| ON.with(|s| s.get())).map(|t| t.flag)
}

pub fn wanted(p: &Plan) -> Vec<&'static Tier> {
    TIERS.iter().filter(|t| p.bottomless_bags && (t.family.is_some() || p.bag.on())).collect()
}

pub fn add(d: &Data, w: &World, p: &Plan, free: &[LocId], base: &mut Placement) -> Res<Vec<String>> {
    let mut notes: Vec<String> = Vec::new();
    for t in wanted(p) {
        let name: &str = t.item(p.separate_bags);
        let it: ItemId = w.item(name).ok_or_else(|| E::Msg(format!("{SETTING}: {name} is not a logic item")))?;
        let spot: Option<LocId> = crate::boss_souls::pool::spots(d, w, free, base).first().copied();
        notes.push(match spot {
            Some(l) => {
                base.put(l, it);
                format!("{NAME}: one more {name} takes the place of a junk item.")
            }
            None => format!("{NAME}: the pool holds no junk item to turn into one more {name}, so that bag never becomes bottomless."),
        });
    }
    Ok(notes)
}

pub fn fit_actors(d: &Data, p: &Plan, item: &str, want: usize, acts: &mut Vec<String>) {
    if !wanted(p).iter().any(|t| t.item(p.separate_bags) == item) {
        if p.bottomless_bags {
            crate::boss_souls::pool::fit_actors(d, item, want, acts);
        }
        return;
    }
    if acts.len() < want {
        crate::slice::chest_targets::adjust(d, item, (want - acts.len()) as isize, acts);
    }
    acts.truncate(want);
}

pub fn flags(seed: &SeedFile, p: &Plan, kit: &Kit, skipped: &[&str]) -> Res<Vec<(String, bool)>> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for t in &TIERS {
        let item: &str = t.item(p.separate_bags);
        let start: usize = kit.take.iter().filter(|x| x.logic == item).map(|x| x.count as usize).sum();
        let given: usize = skipped.iter().filter(|l| seed.placements.get(**l).is_some_and(|i| i == item)).count();
        let n: usize = t.copies(p.separate_bags)?;
        out.push((t.flag.to_string(), start + given > n));
        out.push((t.seen.to_string(), start + given >= n));
    }
    Ok(out)
}
