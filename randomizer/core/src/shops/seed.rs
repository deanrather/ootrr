use std::collections::BTreeMap as BM;

use crate::error::{Error as E, Res};
use crate::settings::seed::{SeedFile, ShopEntry};
use crate::shops::data::{is_loc, table, Table};
use crate::shops::layout::{Layout, Place};
use crate::shops::plan::Opts;
use crate::slice::data::Data;

pub fn entries(l: &Layout) -> BM<String, ShopEntry> {
    l.places
        .iter()
        .map(|p| (p.loc.clone(), ShopEntry { item: p.item.clone(), price: p.price as i64, deal: p.deal, pool: if p.deal { p.pool.clone() } else { String::new() } }))
        .collect()
}

pub fn reprice(seed: &mut SeedFile, l: &mut Layout) {
    for p in l.places.iter_mut().filter(|p| p.deal) {
        if seed.junk.contains_key(&p.loc) && !crate::item_pool::junk_fill::is_shield(&p.item) {
            p.price = crate::item_pool::junk_fill::price(&p.item);
            if let Some(e) = seed.shops.get_mut(&p.loc) {
                e.price = i64::from(p.price);
            }
        }
    }
}

pub fn layout(seed: &SeedFile) -> Res<Option<Layout>> {
    if seed.shops.is_empty() {
        return Ok(None);
    }
    let t: &Table = table()?;
    let mut places: Vec<Place> = Vec::new();
    for s in &t.slots {
        let e: &ShopEntry = seed.shops.get(&s.name).ok_or_else(|| E::Msg(format!("the seed file has no shop entry for {}", s.name)))?;
        let actor: String = if e.deal { String::new() } else { t.slots.iter().find(|x| x.item == e.item).map(|x| x.actor.clone()).ok_or_else(|| E::Msg(format!("{} at {} is not a shop good", e.item, s.name)))? };
        if e.deal && seed.placements.get(&s.name) != Some(&e.item) {
            return Err(E::Msg(format!("the shop deal {} does not match its placement", s.name)));
        }
        places.push(Place { loc: s.name.clone(), item: e.item.clone(), actor, price: e.price as i32, deal: e.deal, pool: e.pool.clone() });
    }
    if seed.shops.len() != t.slots.len() {
        return Err(E::Format("the seed file lists a shop slot this build does not know"));
    }
    Ok(Some(Layout { places, cut: 0 }))
}

pub fn check(o: &Opts, seed: &SeedFile) -> Res<()> {
    match (o.on(), seed.shops.is_empty()) {
        (true, true) => Err(E::Format("this seed turns shop shuffle on but its file has no shop table, generate it again with this build")),
        (false, false) => Err(E::Format("this seed file has a shop table but its settings leave the shops vanilla")),
        _ => Ok(()),
    }
}

pub fn delta(seed: &SeedFile, item: &str) -> isize {
    let mut here: isize = 0;
    for (loc, e) in &seed.shops {
        if !e.deal {
            continue;
        }
        if e.pool == item {
            here += 1;
        }
        if seed.placements.get(loc).is_some_and(|g| g == item) {
            here -= 1;
        }
    }
    here
}

pub fn balance(d: &Data, seed: &SeedFile, item: &str, acts: &mut Vec<String>) {
    crate::slice::chest_targets::adjust(d, item, delta(seed, item), acts);
}

pub fn skip(loc: &str) -> bool {
    is_loc(loc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::shops::layout::{fill_deals, make};
    use crate::shops::plan::{Level, Prices};

    #[test]
    fn feat_junk_fill_shelves_cost_their_item_price_and_every_other_shelf_keeps_its_own() {
        use crate::settings::Value;
        use crate::slice::generate::{generate_data, prepare, GenOpts, Generated};
        let d: Data = Data::load().unwrap();
        let mut s: Settings = Settings::default();
        s.set("shuffle_shops", Value::s("deals_4")).unwrap();
        s.set(crate::item_pool::SETTING, Value::s("generous")).unwrap();
        let (mut junk, mut kept): (usize, usize) = (0, 0);
        for n in 0..3 {
            let seed: String = format!("junk shelves {n}");
            let g: Generated = generate_data(&d, &s, &seed, &GenOpts::default()).unwrap();
            let drawn: Layout = prepare(&d, &s, &seed, &[]).unwrap().lay.unwrap();
            let sold: Layout = layout(&g.seed_file).unwrap().unwrap();
            for (was, now) in drawn.places.iter().zip(&sold.places) {
                match g.junk.get(&now.loc).filter(|r| !crate::item_pool::junk_fill::is_shield(r.primary)) {
                    Some(r) => {
                        assert!(now.deal, "{}", now.loc);
                        assert_eq!(now.price, crate::item_pool::junk_fill::price(r.primary), "{}", now.loc);
                        assert_eq!(now.item, r.primary, "{}", now.loc);
                        junk += 1;
                    }
                    None if now.deal && was.deal => {
                        assert_eq!(now.price, was.price, "{}", now.loc);
                        kept += 1;
                    }
                    None if now.deal => assert!(drawn.deals().any(|p| p.price == now.price && p.pool == now.pool), "{}", now.loc),
                    None => {
                        assert!(!was.deal || crate::shops::ammo::Kind::of(&now.item).is_some(), "{} sells {}", now.loc, now.item);
                        assert!(table().unwrap().slots.iter().any(|x| x.item == now.item && x.price == now.price), "{}", now.loc);
                    }
                }
            }
        }
        println!("{junk} junk shelves, {kept} other deals");
        assert!(junk > 0 && kept > 0);
    }

    #[test]
    fn a_layout_survives_the_seed_file() {
        let o: Opts = Opts { level: Level::Deals(1), prices: Prices::Weighted, min: 20, max: 400, ..Opts::default() };
        let mut l: Layout = make(&o, "seed rt", crate::shops::layout::Room::any(64)).unwrap();
        let got: BM<String, String> = l.deals().map(|p| (p.loc.clone(), "Boomerang".to_string())).collect();
        fill_deals(&mut l, &got).unwrap();
        let mut f: SeedFile = SeedFile::new("seed rt", &Settings::default(), "g", got.clone()).unwrap();
        f.shops = entries(&l);
        let back: SeedFile = SeedFile::parse(&f.to_text()).unwrap();
        assert_eq!(layout(&back).unwrap().unwrap(), l);
        let d: Data = Data::load().unwrap();
        let mut acts: Vec<String> = Vec::new();
        let rupee: String = l.deals().next().unwrap().pool.clone();
        balance(&d, &back, &rupee, &mut acts);
        assert!(!acts.is_empty());
        let mut boom: Vec<String> = vec!["Item_Boomerang".into(); 9];
        balance(&d, &back, "Boomerang", &mut boom);
        assert_eq!(boom.len(), 9 - l.deal_count());
        assert!(check(&o, &back).is_ok());
        assert!(check(&Opts::default(), &back).is_err());
        assert!(check(&o, &SeedFile::new("x", &Settings::default(), "g", BM::new()).unwrap()).is_err());
    }
}
