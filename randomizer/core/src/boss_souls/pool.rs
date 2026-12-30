use crate::boss_souls::{Boss, Mode};
use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::slice::data::Data;
use crate::slice::support::Plan;
use crate::world::{LocId, Placement, World};

pub fn counted(d: &Data, loc: &str) -> bool {
    !crate::pot_slice::targets::is_loc(d, loc) && !crate::slice::skulls::is_skull(d, loc) && !crate::shops::seed::skip(loc) && !crate::flow_extra::trade::is(loc)
}

pub fn spots(d: &Data, w: &World, free: &[LocId], base: &Placement) -> Vec<LocId> {
    crate::pool_slots::take_junk(d, w, free, base, Some(&|n: &str| counted(d, n)), None)
}

pub const SHORT: &str = "boss souls: each soul takes the place of a junk item of the pool";

pub fn fits(d: &Data, item: &str) -> bool {
    crate::pool_slots::tier(d, item).is_some()
}

pub fn homes(d: &Data, w: &World, p: &Plan, free: &[LocId], b: &Boss) -> usize {
    let Some(it) = w.item(b.item) else { return 0 };
    free.iter().filter(|l| crate::slice::generate::allowed(d, w, p, it, **l)).count()
}

pub fn add(d: &Data, w: &World, p: &Plan, free: &[LocId], base: &mut Placement) -> Res<Vec<String>> {
    let m: Mode = p.souls;
    let n: usize = m.bosses().len();
    let spots: Vec<LocId> = spots(d, w, free, base);
    if spots.len() < n {
        return Err(E::Msg(format!("{SHORT}: the pool holds {} and the {n} souls need one each. Shuffle chests, freestanding items, pots or more checks", spots.len())));
    }
    for b in m.bosses() {
        let h: usize = homes(d, w, p, free, b);
        if h < n {
            return Err(E::Msg(format!("boss souls: only {h} shuffled spots can hold {}, shuffle more chests, NPC gifts, freestanding items, shops or Gold Skulltulas", b.item)));
        }
    }
    let mut picked: Vec<(LocId, ItemId)> = Vec::new();
    for (b, l) in m.bosses().iter().zip(spots) {
        let it: ItemId = w.item(b.item).ok_or_else(|| E::Msg(format!("boss souls: {} is not a logic item", b.item)))?;
        picked.push((l, it));
    }
    for (l, it) in picked {
        base.put(l, it);
    }
    Ok(vec![format!("Boss souls: {n} low rupees of the pool became the {n} boss souls.")])
}

pub fn fit_actors(d: &Data, item: &str, want: usize, acts: &mut Vec<String>) {
    if fits(d, item) && acts.len() > want {
        acts.truncate(want);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Settings, Value};
    use crate::slice::fill::vanilla_place;
    use crate::slice::logic::world_with;
    use crate::slice::support::plan;

    fn of(m: Mode, chests: &str) -> (Data, World, Plan) {
        let d: Data = Data::load().unwrap();
        let mut s: Settings = Settings::default();
        crate::boss_souls::set(&mut s, m).unwrap();
        s.set("shuffle_chests", Value::s(chests)).unwrap();
        let p: Plan = plan(&s).unwrap();
        let w: World = world_with(&d, &p.logic()).unwrap();
        (d, w, p)
    }

    #[test]
    fn each_soul_takes_the_place_of_one_low_rupee_wherever_it_lies() {
        for m in [Mode::Dungeons, Mode::All] {
            let (d, w, p): (Data, World, Plan) = of(m, "all");
            let v: Placement = vanilla_place(&w, &d).unwrap();
            let free: Vec<LocId> = w.real.clone();
            let mut b: Placement = v.clone();
            let notes: Vec<String> = add(&d, &w, &p, &free, &mut b).unwrap();
            assert_eq!(notes.len(), 1);
            let mut moved: usize = 0;
            for l in &free {
                if b.get(*l) != v.get(*l) {
                    moved += 1;
                    assert!(v.get(*l).is_some_and(|i| fits(&d, &w.items.names[i])));
                    assert!(b.get(*l).is_some_and(|i| crate::boss_souls::is_item(&w.items.names[i])));
                    assert!(counted(&d, &w.locs[*l].name));
                }
            }
            assert_eq!(moved, m.bosses().len());
            for s in m.bosses() {
                let i: ItemId = w.item(s.item).unwrap();
                assert_eq!(free.iter().filter(|l| b.get(**l) == Some(i)).count(), 1, "{}", s.item);
            }
            let mut none: Placement = v.clone();
            assert!(add(&d, &w, &p, &[], &mut none).is_err());
        }
        let d: Data = Data::load().unwrap();
        let mut acts: Vec<String> = vec!["A".to_string(); 5];
        fit_actors(&d, "Rupees (5)", 3, &mut acts);
        assert_eq!(acts.len(), 3);
        fit_actors(&d, "Kokiri Sword", 1, &mut acts);
        assert_eq!(acts.len(), 3);
    }

    #[test]
    fn feat_souls_use_up_the_low_rupees_before_supplies_and_big_rupees() {
        let (d, w, p): (Data, World, Plan) = of(Mode::Dungeons, "all");
        let n: usize = Mode::Dungeons.bosses().len();
        let v: Placement = vanilla_place(&w, &d).unwrap();
        let at = |t: usize| spots(&d, &w, &w.real, &v).into_iter().filter(|l| crate::pool_slots::tier(&d, &w.items.names[v.get(*l).unwrap()]) == Some(t)).collect::<Vec<LocId>>();
        let (low, mid, high): (Vec<LocId>, Vec<LocId>, Vec<LocId>) = (at(0), at(1), at(2));
        assert!(low.len() > 2 && mid.len() >= n && high.len() > 2);
        let left = |free: &[LocId]| {
            let mut b: Placement = v.clone();
            for l in &w.real {
                if !free.contains(l) {
                    b.item[*l] = None;
                }
            }
            add(&d, &w, &p, &w.real, &mut b).unwrap();
            free.iter().copied().filter(|l| b.get(*l) == v.get(*l)).collect::<Vec<LocId>>()
        };
        let free: Vec<LocId> = [&high[..2], &mid[..n], &low[..2]].concat();
        let kept: Vec<LocId> = left(&free);
        assert!(low[..2].iter().all(|l| !kept.contains(l)));
        assert!(high[..2].iter().all(|l| kept.contains(l)));
        assert_eq!(mid[..n].iter().filter(|l| kept.contains(l)).count(), 2);
        let free: Vec<LocId> = [&high[..2], &mid[..n - 3], &low[..2]].concat();
        let kept: Vec<LocId> = left(&free);
        assert_eq!(kept.len(), 1);
        assert!(high.contains(&kept[0]));
    }

    #[test]
    fn with_chests_off_the_souls_still_find_homes() {
        let (d, w, p): (Data, World, Plan) = of(Mode::All, "off");
        let pk: crate::slice::pick::Pick = crate::slice::pick::pick(&d, &w, &p);
        for b in Mode::All.bosses() {
            let h: usize = homes(&d, &w, &p, &pk.free, b);
            eprintln!("chests off: {h} shuffled spots can hold {}", b.item);
            assert!(h >= Mode::All.bosses().len(), "{} {h}", b.item);
        }
    }

    #[test]
    fn too_few_homes_is_refused_and_leaves_the_pool_alone() {
        let (d, w, p): (Data, World, Plan) = of(Mode::Dungeons, "all");
        let v: Placement = vanilla_place(&w, &d).unwrap();
        let few: Vec<LocId> = spots(&d, &w, &w.real, &v).into_iter().take(Mode::Dungeons.bosses().len() - 1).collect();
        let mut b: Placement = v.clone();
        let e: String = add(&d, &w, &p, &few, &mut b).unwrap_err().to_string();
        assert!(e.contains(SHORT) && e.contains("the pool holds 7 and the 8 souls need one each"), "{e}");
        assert!((0..w.locs.len()).all(|l| b.get(l) == v.get(l)));
    }
}
