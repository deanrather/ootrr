use crate::enemy_souls::souls::SOULS;
use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::slice::data::Data;
use crate::slice::support::Plan;
use crate::world::{LocId, Placement, World};

pub const SHORT: &str = "enemy souls: each soul takes the place of a junk item of the pool";

pub fn add(d: &Data, w: &World, p: &Plan, free: &[LocId], base: &mut Placement) -> Res<Vec<String>> {
    let n: usize = SOULS.len();
    let spots: Vec<LocId> = crate::boss_souls::pool::spots(d, w, free, base);
    if spots.len() < n {
        return Err(E::Msg(format!("{SHORT}: the pool has {} left and the {n} souls need one each. Shuffle chests (all or dungeons), freestanding items, pots or more checks", spots.len())));
    }
    for b in &SOULS {
        let h: usize = crate::boss_souls::pool::homes(d, w, p, free, b);
        if h < n {
            return Err(E::Msg(format!("enemy souls: only {h} shuffled spots can hold {}, shuffle more chests, NPC gifts, freestanding items, shops or Gold Skulltulas", b.item)));
        }
    }
    let mut picked: Vec<(LocId, ItemId)> = Vec::with_capacity(n);
    for (b, l) in SOULS.iter().zip(spots) {
        let it: ItemId = w.item(b.item).ok_or_else(|| E::Msg(format!("enemy souls: {} is not a logic item", b.item)))?;
        picked.push((l, it));
    }
    for (l, it) in picked {
        base.put(l, it);
    }
    Ok(vec![format!("Enemy souls: {n} low rupees of the pool became the {n} enemy souls.")])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap as BM;

    use super::*;
    use crate::settings::presets::{builtin, Preset};
    use crate::settings::{Settings, Value};
    use crate::slice::fill::vanilla_place;
    use crate::slice::generate::{generate_data, GenOpts, Generated};
    use crate::slice::logic::world_with;
    use crate::slice::support::plan;

    fn on(base: &Settings, bosses: bool) -> Settings {
        let mut s: Settings = base.clone();
        s.set(crate::enemy_souls::SETTING, Value::Bool(true)).unwrap();
        if bosses {
            crate::boss_souls::set(&mut s, crate::boss_souls::Mode::All).unwrap();
        }
        if s.text(crate::qol::NAVI).is_ok_and(|v| v == "off") {
            s.set(crate::qol::NAVI, Value::s("dungeons")).unwrap();
        }
        s
    }

    #[test]
    fn every_enemy_soul_is_placed_exactly_once_in_every_preset_seed_that_is_not_refused() {
        let d: Data = Data::load().unwrap();
        let ps: Vec<Preset> = builtin().unwrap();
        let mut built: usize = 0;
        for p in &ps {
            let base: Settings = p.apply(&Settings::default()).unwrap();
            for bosses in [false, true] {
                let s: Settings = on(&base, bosses);
                if let Err(e) = plan(&s) {
                    eprintln!("{} bosses {bosses}: the preset itself is refused, {e}", p.id);
                    continue;
                }
                for n in 0..2 {
                    let g: Generated = match generate_data(&d, &s, &format!("enemy souls {} {bosses} {n}", p.id), &GenOpts::default()) {
                        Ok(g) => g,
                        Err(e) if e.to_string().contains(SHORT) => {
                            eprintln!("{} bosses {bosses} seed {n}: refused, {e}", p.id);
                            continue;
                        }
                        Err(e) => panic!("{} bosses {bosses} {n}: {e}", p.id),
                    };
                    let mut at: BM<&str, usize> = BM::new();
                    for it in g.seed_file.placements.values() {
                        if crate::enemy_souls::is_item(it) {
                            *at.entry(it.as_str()).or_default() += 1;
                        }
                    }
                    for b in &SOULS {
                        assert_eq!(at.get(b.item).copied(), Some(1), "{} bosses {bosses} {n}: {}", p.id, b.item);
                    }
                    assert_eq!(at.len(), SOULS.len());
                    built += 1;
                }
            }
        }
        eprintln!("{built} preset seeds placed all {} souls once", SOULS.len());
        assert!(built >= 2 * ps.len(), "{built}");
    }

    #[test]
    fn a_planted_short_pool_is_refused_and_leaves_the_pool_unchanged() {
        let d: Data = Data::load().unwrap();
        let s: Settings = on(&Settings::default(), false);
        let p: crate::slice::support::Plan = plan(&s).unwrap();
        let w: World = world_with(&d, &p.logic()).unwrap();
        let v: Placement = vanilla_place(&w, &d).unwrap();
        let all: Vec<LocId> = crate::boss_souls::pool::spots(&d, &w, &w.real, &v);
        assert!(all.len() >= SOULS.len(), "{}", all.len());
        let few: Vec<LocId> = all.into_iter().take(SOULS.len() - 1).collect();
        let mut b: Placement = v.clone();
        let e: String = add(&d, &w, &p, &few, &mut b).unwrap_err().to_string();
        assert!(e.contains(SHORT) && e.contains("the pool has 35 left and the 36 souls need one each"), "{e}");
        assert!((0..w.locs.len()).all(|l| b.get(l) == v.get(l)));
        let mut none: Placement = v.clone();
        assert!(add(&d, &w, &p, &[], &mut none).is_err());
        assert!((0..w.locs.len()).all(|l| none.get(l) == v.get(l)));
    }

    #[test]
    fn with_the_setting_off_default_seeds_and_reports_are_unchanged() {
        let d: Data = Data::load().unwrap();
        for n in 0..3 {
            let a: Generated = generate_data(&d, &Settings::default(), &format!("enemy souls off {n}"), &GenOpts::default()).unwrap();
            let mut s: Settings = Settings::default();
            s.set(crate::enemy_souls::SETTING, Value::Bool(false)).unwrap();
            let b: Generated = generate_data(&d, &s, &format!("enemy souls off {n}"), &GenOpts::default()).unwrap();
            assert_eq!(a.seed_file.placements, b.seed_file.placements);
            assert_eq!(a.report, b.report);
            assert!(a.seed_file.placements.values().all(|i| !crate::enemy_souls::is_item(i)));
        }
    }
}
