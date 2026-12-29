pub mod stage;
#[cfg(test)]
mod tests;

use std::cell::Cell;

use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::settings::seed::SeedFile;
use crate::settings::Settings;
use crate::slice::data::{Data, Item};
use crate::slice::support::Plan;
use crate::world::{LocId, Placement, World};

pub const SETTING: &str = "separate_quiver_and_seed_bag";
pub const NUM: u16 = 780;
pub const LABEL: &str = "Separate Quiver & Seed Bag";
pub const LOGIC: &str = "ootrr_separate_bags";
pub const BOW: &str = "Bow";
pub const SLINGSHOT: &str = "Slingshot";
pub const QUIVER: &str = "Progressive Quiver";
pub const SEED_BAG: &str = "Progressive Seed Bag";
pub const QUIVER_FAMILY: &str = "Quiver";
pub const SEED_BAG_FAMILY: &str = "SeedBag";
pub const PAIRS: [(&str, &str); 2] = [(BOW, QUIVER), (SLINGSHOT, SEED_BAG)];
pub const COPIES: usize = 3;
const HOMES: [(&str, &str); 4] = [
    ("GF HBA 1500 Points", QUIVER),
    ("Kak Shooting Gallery Reward", QUIVER),
    ("LW Target in Woods", SEED_BAG),
    ("Market Shooting Gallery Reward", SEED_BAG),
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
    Ok(enter(on(&seed.settings()?.settings)?))
}

pub fn active() -> bool {
    ON.with(|s| s.get())
}

pub fn read(s: &Settings, bad: &mut Vec<String>) -> bool {
    crate::slice::support::toggle(s, SETTING, bad)
}

pub fn on(s: &Settings) -> Res<bool> {
    Ok(s.flag(SETTING)?)
}

pub fn wanted(over: &[(&str, &str)]) -> bool {
    over.iter().any(|(k, v)| *k == LOGIC && *v == "true")
}

pub fn is_item(name: &str) -> bool {
    PAIRS.iter().any(|(_, b)| *b == name)
}

pub fn bag_of(weapon: &str) -> Option<&'static str> {
    PAIRS.iter().find(|(w, _)| *w == weapon).map(|(_, b)| *b)
}

pub fn needs() -> Vec<(String, String)> {
    PAIRS.iter().map(|(w, b)| (w.to_string(), b.to_string())).collect()
}

pub fn split(d: &Data) -> bool {
    d.item(BOW).is_some_and(|i| i.tiers.is_empty())
}

pub fn prize_family(d: &Data, family: &'static str) -> &'static str {
    match family {
        "Slingshot" if split(d) => SEED_BAG_FAMILY,
        "Bow" if split(d) => QUIVER_FAMILY,
        _ => family,
    }
}

pub fn with(mut d: Data, on: bool) -> Data {
    if !on {
        return d;
    }
    for (weapon, bag) in PAIRS {
        if let Some(i) = d.item_ix.get(weapon).copied() {
            let it: &mut Item = &mut d.items[i];
            it.tiers.clear();
        }
        let first: Option<String> = d.item(bag).and_then(|i| i.actor.clone());
        if let Some(a) = first.filter(|a| !d.flow.accept.contains(a)) {
            d.flow.accept.push(a);
        }
    }
    for (loc, item) in HOMES {
        d.vanilla.insert(loc.to_string(), item.to_string());
    }
    d
}

pub fn load(s: &Settings) -> Res<Data> {
    Ok(with(crate::child_wallet::load(s)?, on(s)?))
}

pub fn pool(d: &Data, w: &World, p: &Plan, free: &[LocId], base: &mut Placement) -> Res<Vec<String>> {
    if !p.separate_bags {
        return Ok(Vec::new());
    }
    let mut notes: Vec<String> = Vec::new();
    for (_, bag) in PAIRS {
        let it: ItemId = w.item(bag).ok_or_else(|| E::Msg(format!("{SETTING}: {bag} is not a logic item")))?;
        let have: usize = free.iter().filter(|l| base.get(**l) == Some(it)).count();
        let spots: Vec<LocId> = crate::boss_souls::pool::spots(d, w, free, base);
        let add: usize = COPIES.saturating_sub(have).min(spots.len());
        if have + add == 0 {
            return Err(E::Msg(format!("{LABEL}: the pool holds no junk item to turn into a {bag}. Shuffle more checks")));
        }
        for l in spots.into_iter().take(add) {
            base.put(l, it);
        }
        notes.push(format!("{LABEL}: the pool holds {} of {bag}, {add} in place of junk items.", have + add));
    }
    Ok(notes)
}

pub fn fit_actors(d: &Data, on: bool, item: &str, want: usize, acts: &mut Vec<String>) {
    if !on {
        return;
    }
    if is_item(item) && acts.len() < want {
        crate::slice::chest_targets::adjust(d, item, (want - acts.len()) as isize, acts);
    }
    crate::boss_souls::pool::fit_actors(d, item, want, acts);
}

pub fn spoiler(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len());
    for l in text.split_inclusive('\n') {
        if l.starts_with("  Progressive Bow: Fairy Bow with") {
            out.push_str("  Progressive Quiver: Quiver (30 arrows), then the big quiver (40), then the biggest quiver (50)\n");
        } else if l.starts_with("  Progressive Slingshot: Fairy Slingshot with") {
            out.push_str("  Progressive Seed Bag: Seed Bag (30 Deku Seeds), then the big seed bag (40), then the biggest seed bag (50)\n");
        } else {
            out.push_str(&l.replace("Progressive Bow", BOW).replace("Progressive Slingshot", SLINGSHOT));
        }
    }
    out
}
