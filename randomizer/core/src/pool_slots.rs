use crate::logic_items::ItemId;
use crate::rng::Rng;
use crate::slice::data::Data;
use crate::slice::place_rules::junk;
use crate::slice::remake_overworld::SEED;
use crate::slice::silver::is_spot;
use crate::world::{LocId, Placement, World};

const LOW: [&str; 2] = ["Rupees (5)", "Rupee (1)"];
const RED: &str = "Rupees (20)";
const HIGH: [&str; 2] = ["Rupees (50)", "Rupees (200)"];

pub(crate) fn tier(d: &Data, item: &str) -> Option<usize> {
    if LOW.contains(&item) {
        Some(0)
    } else if HIGH.contains(&item) {
        Some(2)
    } else {
        (junk(d, item) || item == SEED).then_some(1)
    }
}

fn rank(item: &str) -> usize {
    LOW.iter().chain([&RED]).position(|n| *n == item).unwrap_or(LOW.len() + 1)
}

pub(crate) fn take_junk(d: &Data, w: &World, free: &[LocId], base: &Placement, only: Option<&dyn Fn(&str) -> bool>, rng: Option<&mut Rng>) -> Vec<LocId> {
    let mut tiers: [Vec<(usize, LocId)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for l in free {
        let name: &str = &w.locs[*l].name;
        let Some(i) = base.get(*l).filter(|i: &ItemId| !w.items.adv[*i]) else { continue };
        if is_spot(name) || only.is_some_and(|f| !f(name)) {
            continue;
        }
        let item: &str = &w.items.names[i];
        if let Some(t) = tier(d, item) {
            tiers[t].push((rank(item), *l));
        }
    }
    for t in &mut tiers {
        t.sort_unstable();
    }
    if let Some(r) = rng {
        for t in &mut tiers {
            r.shuffle(t);
        }
    }
    tiers.into_iter().flatten().map(|x| x.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Settings, Value};
    use crate::slice::fill::vanilla_place;
    use crate::slice::logic::world_with;
    use crate::slice::support::{plan, Plan};

    fn setup() -> (Data, World, Placement) {
        let d: Data = Data::load().unwrap();
        let mut s: Settings = Settings::default();
        s.set("shuffle_chests", Value::s("all")).unwrap();
        s.set("shuffle_freestanding_items", Value::s("all")).unwrap();
        let p: Plan = plan(&s).unwrap();
        let w: World = world_with(&d, &p.logic()).unwrap();
        let v: Placement = vanilla_place(&w, &d).unwrap();
        (d, w, v)
    }

    fn tiers(d: &Data, w: &World, b: &Placement, at: &[LocId]) -> Vec<usize> {
        at.iter().map(|l| tier(d, &w.items.names[b.get(*l).unwrap()]).unwrap()).collect()
    }

    #[test]
    fn feat_low_rupees_go_before_supplies_and_big_rupees_go_last() {
        let d: Data = Data::load().unwrap();
        for (item, want) in [
            ("Rupee (1)", Some(0)),
            ("Rupees (5)", Some(0)),
            ("Rupees (20)", Some(1)),
            ("Bombs (5)", Some(1)),
            ("Recovery Heart", Some(1)),
            ("Magic Jar (Large)", Some(1)),
            (SEED, Some(1)),
            ("Rupees (50)", Some(2)),
            ("Rupees (200)", Some(2)),
            ("Map (Deku Tree)", None),
            ("Compass (Deku Tree)", None),
            ("Piece of Heart (Out of Logic)", None),
            ("Piece of Heart", None),
            ("Bow", None),
            ("Sold Out", None),
        ] {
            assert_eq!(tier(&d, item), want, "{item}");
        }
    }

    #[test]
    fn feat_a_shuffle_keeps_the_tiers_in_order_and_the_same_spots() {
        let (d, w, v): (Data, World, Placement) = setup();
        let plain: Vec<LocId> = take_junk(&d, &w, &w.real, &v, None, None);
        let mut r: Rng = Rng::from_text("pool slots");
        let mixed: Vec<LocId> = take_junk(&d, &w, &w.real, &v, None, Some(&mut r));
        let order: Vec<usize> = tiers(&d, &w, &v, &plain);
        assert!(order.is_sorted());
        assert!((0..3).all(|t| order.contains(&t)), "{order:?}");
        assert!(plain.iter().map(|l| rank(&w.items.names[v.get(*l).unwrap()])).is_sorted());
        assert_eq!(tiers(&d, &w, &v, &mixed), order);
        assert_ne!(mixed, plain);
        let mut back: Vec<LocId> = mixed.clone();
        back.sort_unstable();
        let mut all: Vec<LocId> = plain.clone();
        all.sort_unstable();
        assert_eq!(back, all);
        let mut turned: Vec<LocId> = w.real.clone();
        turned.reverse();
        assert_eq!(take_junk(&d, &w, &turned, &v, None, None), plain);
    }

    #[test]
    fn feat_key_items_silver_rupee_spots_and_refused_spots_are_never_taken() {
        let (d, w, v): (Data, World, Placement) = setup();
        let low: ItemId = w.item("Rupee (1)").unwrap();
        let silver: LocId = (0..w.locs.len()).find(|l| is_spot(&w.locs[*l].name)).unwrap();
        let mut b: Placement = v.clone();
        b.put(silver, low);
        let mut free: Vec<LocId> = w.real.clone();
        free.push(silver);
        let all: Vec<LocId> = take_junk(&d, &w, &free, &b, None, None);
        assert!(!all.contains(&silver));
        assert!(all.iter().all(|l| !w.items.adv[b.get(*l).unwrap()]));
        let first: LocId = all[0];
        let name: &str = &w.locs[first].name;
        let rest: Vec<LocId> = take_junk(&d, &w, &free, &b, Some(&|n: &str| n != name), None);
        assert_eq!(rest, all[1..]);
        let mut key: World = w.clone();
        key.items.adv[b.get(first).unwrap()] = true;
        assert!(!take_junk(&d, &key, &free, &b, None, None).contains(&first));
    }
}
