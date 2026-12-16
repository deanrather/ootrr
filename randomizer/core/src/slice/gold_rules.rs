use std::collections::BTreeSet as BS;

use crate::error::{Error as E, Res as R};
use crate::logic_json::Json as JS;
use crate::slice::data::Data as D;

pub fn names(d: &D) -> Vec<String> {
    let mut all: BS<String> = d.cat.locs.iter().filter(|l| l.kind == crate::slice::skulls::KIND).map(|l| l.name.clone()).collect();
    all.extend(crate::slice::skull_names::extra(d).into_iter().map(str::to_string));
    all.into_iter().collect()
}

pub fn lock(rule: &str) -> String {
    format!("({}) and {}", rule.trim(), crate::gold_souls::TOKEN)
}

pub fn apply(files: &mut [JS], d: &D, on: bool) -> R<usize> {
    if !on {
        return Ok(0);
    }
    let want: BS<String> = names(d).into_iter().collect();
    if want.len() != crate::gold_souls::COUNT {
        return Err(E::Msg(format!("gold skulltula souls: the data names {} Gold Skulltulas instead of {}", want.len(), crate::gold_souls::COUNT)));
    }
    let mut hit: BS<String> = BS::new();
    let mut n: usize = 0;
    for f in files.iter_mut() {
        let JS::Arr(regions) = f else {
            continue;
        };
        for reg in regions.iter_mut() {
            let JS::Obj(fields) = reg else {
                continue;
            };
            for (k, v) in fields.iter_mut() {
                let (JS::Obj(locs), true) = (v, k == "locations") else {
                    continue;
                };
                for (name, rule) in locs.iter_mut() {
                    if !want.contains(name.as_str()) {
                        continue;
                    }
                    if let JS::Str(r) = rule {
                        *rule = JS::Str(lock(r));
                        hit.insert(name.clone());
                        n += 1;
                    }
                }
            }
        }
    }
    if n != crate::gold_souls::COUNT || hit.len() != crate::gold_souls::COUNT {
        let lost: Vec<&String> = want.iter().filter(|w| !hit.contains(*w)).collect();
        return Err(E::Msg(format!("gold skulltula souls: {n} Gold Skulltula rules were found in the logic instead of {}, missing {lost:?}", crate::gold_souls::COUNT)));
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic_items::ItemId as II;
    use crate::rules::{eval as ev, Age as Ag, Ctx as Cx};
    use crate::settings::{Settings as St, Value as Val};
    use crate::slice::logic::world_with as ww;
    use crate::world::World as WO;

    const ON: [(&str, &str); 1] = [(crate::gold_souls::LOGIC, "true")];
    const FALSE_MATCHES: [&str; 5] = ["Market Guard House GS Crate", "Wasteland Near GS Pot 1", "Wasteland Near GS Pot 2", "Wasteland Near GS Pot 3", "Wasteland Near GS Pot 4"];

    fn files() -> Vec<JS> {
        crate::slice::world_files::all().iter().map(|t| crate::logic_json::parse(t).unwrap()).collect()
    }

    fn dump(w: &WO, name: &str) -> String {
        format!("{:?}", w.locs[w.loc(name).unwrap()].rule.node)
    }

    fn passes(w: &WO, name: &str, a: Ag, have: &[u32]) -> bool {
        let l: &crate::world::Loc = &w.locs[w.loc(name).unwrap()];
        let c: Cx = Cx { cnt: have, age: Some(a), tod: 0, region: l.region, q: None };
        l.rule.always || (!l.rule.never && ev(&l.rule.node, &c))
    }

    #[test]
    fn the_hundred_gold_skulltulas_are_chosen_by_what_they_are_and_not_by_name() {
        let d: D = D::load().unwrap();
        let n: Vec<String> = names(&d);
        assert_eq!(n.len(), crate::gold_souls::COUNT);
        for x in FALSE_MATCHES {
            assert!(!n.iter().any(|y| y == x), "{x}");
            assert!(x.contains(" GS "), "{x} is one of the names the old match caught");
            assert!(!crate::slice::skulls::is_skull(&d, x), "{x}");
        }
        for x in ["LW GS Above Theater", "ZR GS Tree", "Colossus GS Tree", "Colossus GS Hill"] {
            assert!(n.iter().any(|y| y == x), "{x}");
        }
        let by_name: usize = d.cat.locs.iter().filter(|l| l.name.contains(" GS ") || l.name.ends_with(" GS")).count();
        println!("GOLD names with GS in them but not Gold Skulltulas: {}", by_name - d.cat.locs.iter().filter(|l| l.kind == crate::slice::skulls::KIND).count());
    }

    #[test]
    fn rules_are_wrapped_once_each_only_with_the_setting_and_a_wrong_count_fails_the_build() {
        let d: D = D::load().unwrap();
        let mut off: Vec<JS> = files();
        let before: Vec<JS> = off.clone();
        assert_eq!(apply(&mut off, &d, false).unwrap(), 0);
        assert_eq!(off, before);
        let mut f: Vec<JS> = files();
        assert_eq!(apply(&mut f, &d, true).unwrap(), crate::gold_souls::COUNT);
        let text: String = format!("{f:?}");
        assert_eq!(text.matches(crate::gold_souls::TOKEN).count(), crate::gold_souls::COUNT);
        let mut twin: Vec<JS> = files();
        let more: Vec<JS> = twin.clone();
        twin.extend(more);
        assert!(apply(&mut twin, &d, true).is_err());
        let mut none: Vec<JS> = Vec::new();
        assert!(apply(&mut none, &d, true).is_err());
    }

    #[test]
    fn with_the_soul_every_gold_skulltula_waits_for_it_and_the_five_false_matches_do_not() {
        let d: D = D::load().unwrap();
        let none: WO = ww(&d, &[]).unwrap();
        let on: WO = ww(&d, &ON).unwrap();
        let n: Vec<String> = names(&d);
        for x in &n {
            assert_ne!(dump(&none, x), dump(&on, x), "{x}");
        }
        for x in FALSE_MATCHES {
            assert_eq!(dump(&none, x), dump(&on, x), "{x}");
        }
        let soul: II = on.item(crate::gold_souls::ITEM).unwrap();
        let all: Vec<II> = d.items.iter().filter(|i| !crate::enemy_souls::is_item(&i.name) && !crate::boss_souls::is_item(&i.name)).filter_map(|i| on.item(&i.name)).collect();
        let mut cnt: Vec<u32> = vec![0; on.items.names.len()];
        for i in &all {
            cnt[*i] = 3;
        }
        let mut with: Vec<u32> = cnt.clone();
        with[soul] = 1;
        let mut got: usize = 0;
        for x in &n {
            for a in [Ag::Child, Ag::Adult] {
                assert!(!passes(&on, x, a, &cnt), "{x} passes without the soul");
            }
            if [Ag::Child, Ag::Adult].iter().any(|a| passes(&on, x, *a, &with)) {
                got += 1;
            }
        }
        println!("GOLD with the soul and every item {got} of {} Gold Skulltula locations pass", n.len());
        assert!(got >= 90, "{got}");
        assert!(none.item(crate::gold_souls::ITEM).is_none());
    }

    #[test]
    fn house_of_skulltula_rewards_and_token_counts_need_the_soul_and_every_seed_still_wins() {
        let d: D = D::load().unwrap();
        for (skulls, n) in [("all", 0), ("all", 1), ("dungeons", 2), ("off", 3)] {
            let mut s: St = St::default();
            s.set("shuffle_skulltulas", Val::s(skulls)).unwrap();
            s.set("shuffle_rewards", Val::s("supported")).unwrap();
            s.set("shuffle_pots", Val::s("all")).unwrap();
            s.set(crate::gold_souls::SETTING, Val::s(crate::gold_souls::ONE)).unwrap();
            let seed: String = format!("gold soul kak {skulls} {n}");
            let g: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &s, &seed, &crate::slice::generate::GenOpts::default()).unwrap();
            let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
            let mut w: WO = ww(&d, &p.logic()).unwrap();
            crate::slice::starts::add(&d, &p, &mut w, &seed).unwrap();
            let mut pl: crate::world::Placement = crate::slice::fill::vanilla_place(&w, &d).unwrap();
            for (loc, item) in &g.seed_file.placements {
                pl.put(w.loc(loc).unwrap(), w.item(item).unwrap());
            }
            let r: crate::search::Search = crate::search::explore(&w, &pl, &[]);
            assert!(r.won(), "{seed}");
            for x in ["Kak 10 Gold Skulltula Reward", "Kak 20 Gold Skulltula Reward", "Kak 30 Gold Skulltula Reward", "Kak 40 Gold Skulltula Reward", "Kak 50 Gold Skulltula Reward"] {
                assert!(r.loc_access(w.loc(x).unwrap()), "{seed}: {x}");
            }
            let home: &str = g.seed_file.placements.iter().find(|(_, i)| i.as_str() == crate::gold_souls::ITEM).map(|(l, _)| l.as_str()).unwrap();
            assert!(!names(&d).iter().any(|x| x == home), "{seed}: the soul lies at {home}, a Gold Skulltula location that needs it");
            let mut without: crate::world::Placement = pl.clone();
            without.item[w.loc(home).unwrap()] = None;
            let r2: crate::search::Search = crate::search::explore(&w, &without, &[]);
            let got: usize = names(&d).iter().filter(|x| r2.loc_access(w.loc(x).unwrap())).count();
            assert_eq!(got, 0, "{seed}: a Gold Skulltula location is reached with the soul taken out of the seed");
            println!("GOLD {seed}: won, rewards reached, soul at {home}, {got} Gold Skulltula locations reached without it");
        }
    }

    #[test]
    fn the_logic_without_the_soul_reaches_no_gold_skulltula_token() {
        let d: D = D::load().unwrap();
        let mut s: St = St::default();
        s.set(crate::gold_souls::SETTING, Val::s(crate::gold_souls::ONE)).unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
        let mut w: WO = ww(&d, &p.logic()).unwrap();
        crate::slice::starts::add(&d, &p, &mut w, "gold soul reach").unwrap();
        let v: crate::world::Placement = crate::slice::fill::vanilla_place(&w, &d).unwrap();
        let soul: II = w.item(crate::gold_souls::ITEM).unwrap();
        let all: Vec<II> = (0..w.items.names.len()).filter(|i| *i != soul).collect();
        let r: crate::search::Search = crate::search::explore(&w, &v, &all);
        let seen: usize = names(&d).iter().filter(|n| r.loc_access(w.loc(n).unwrap())).count();
        assert_eq!(seen, 0, "a Gold Skulltula location is reached without the soul");
        let mut every: Vec<II> = all.clone();
        every.push(soul);
        let r2: crate::search::Search = crate::search::explore(&w, &v, &every);
        let got: usize = names(&d).iter().filter(|n| r2.loc_access(w.loc(n).unwrap())).count();
        println!("GOLD locations reached without the soul: {seen}, with every item and the soul: {got}");
        assert!(got >= 90, "{got}");
    }
}
