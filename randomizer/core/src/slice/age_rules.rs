use std::collections::BTreeMap as BM;

use crate::catalog::Loc;
use crate::error::Res;
use crate::logic_json::Json;
use crate::slice::data::Data;

const ADULT: &str = "is_adult";
const CHILD: &str = "is_child";
const BY_FLOW: [&str; 2] = ["cow", "scrub"];

fn side(files: &[&str]) -> Option<&'static str> {
    if files.is_empty() {
        None
    } else if files.iter().all(|f| f.contains("_Adult")) {
        Some(ADULT)
    } else if files.iter().all(|f| f.contains("_Child")) {
        Some(CHILD)
    } else {
        None
    }
}

pub fn only(d: &Data) -> Res<BM<String, &'static str>> {
    let free: Vec<Loc> = crate::spots::free::locs()?;
    let mut files: BM<&str, Vec<&str>> = BM::new();
    for l in d.cat.locs.iter().chain(d.pots.locs.iter()).chain(free.iter()).filter(|l| !BY_FLOW.contains(&l.kind.as_str())) {
        files.entry(&l.name).or_default().extend(l.refs.iter().flat_map(|r| r.files.iter().map(String::as_str)));
    }
    Ok(files.into_iter().filter_map(|(n, f)| side(&f).map(|a| (n.to_string(), a))).collect())
}

fn loose_or(rule: &str) -> bool {
    rule.match_indices(" or ").any(|(i, _)| rule[..i].matches('(').count() == rule[..i].matches(')').count())
}

fn gate(rule: &str, age: &str) -> Option<String> {
    let r: &str = rule.trim();
    let held: bool = r == age || r.strip_prefix(&format!("{age} and ")).is_some_and(|x| !loose_or(x));
    if held {
        None
    } else if r == "True" {
        Some(age.to_string())
    } else {
        Some(format!("{age} and ({r})"))
    }
}

pub fn apply(files: &mut [Json], d: &Data) -> Res<usize> {
    let ages: BM<String, &'static str> = only(d)?;
    let mut n: usize = 0;
    for f in files.iter_mut() {
        let Json::Arr(regions) = f else { continue };
        for r in regions.iter_mut() {
            let Json::Obj(fields) = r else { continue };
            let Some((_, Json::Obj(locs))) = fields.iter_mut().find(|(k, _)| k == "locations") else { continue };
            for (name, rule) in locs.iter_mut() {
                let Some(new) = ages.get(name).and_then(|a| gate(rule.as_str().unwrap_or("True"), a)) else { continue };
                *rule = Json::Str(new);
                n += 1;
            }
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{eval, Age, Ctx};
    use crate::slice::logic::world_with;
    use crate::world::{Loc as Spot, World};

    #[test]
    fn a_rule_that_already_wants_the_age_is_left_alone() {
        assert_eq!(gate("is_child and (Slingshot or Boomerang)", CHILD), None);
        assert_eq!(gate("is_child", CHILD), None);
        assert_eq!(gate("is_child and Slingshot or Bow", CHILD).as_deref(), Some("is_child and (is_child and Slingshot or Bow)"));
        assert_eq!(gate("True", ADULT).as_deref(), Some("is_adult"));
    }

    fn open(w: &World, name: &str, age: Age) -> bool {
        let cnt: Vec<u32> = vec![200; w.items.names.len()];
        let l: &Spot = &w.locs[w.loc(name).unwrap_or_else(|| panic!("{name}"))];
        (0..3).any(|tod| {
            let c: Ctx = Ctx { cnt: &cnt, age: Some(age), tod, region: l.region, q: None };
            l.rule.always || (!l.rule.never && eval(&l.rule.node, &c))
        })
    }

    #[test]
    fn a_rule_is_held_to_its_age_once() {
        assert_eq!(gate("True", ADULT).as_deref(), Some("is_adult"));
        assert_eq!(gate("adult_cut", ADULT).as_deref(), Some("is_adult and (adult_cut)"));
        assert_eq!(gate("is_child and can_cut_shrubs", CHILD), None);
        assert_eq!(gate("is_child", CHILD), None);
        assert_eq!(gate("is_adult and Bow or Slingshot", ADULT).as_deref(), Some("is_adult and (is_adult and Bow or Slingshot)"));
    }

    #[test]
    fn no_check_is_open_to_an_age_whose_maps_lack_it_with_or_without_ageless_items() {
        let d: Data = Data::load().unwrap();
        let ages: BM<String, &'static str> = only(&d).unwrap();
        let mut over: Vec<(&str, &str)> = crate::spots::FULL.to_vec();
        for ageless in [false, true] {
            if ageless {
                over.extend(crate::ageless::ALL_IDS.iter().map(|k| (*k, "true")));
            }
            let w: World = world_with(&d, &over).unwrap();
            let mut seen: usize = 0;
            for (name, age) in ages.iter().filter(|(n, _)| w.loc(n).is_some()) {
                let other: Age = if *age == ADULT { Age::Child } else { Age::Adult };
                assert!(!open(&w, name, other), "{name} is {age} only, ageless {ageless}");
                seen += 1;
            }
            assert!(seen > 400, "{seen}");
            assert!(open(&w, "HF Wetlands Crater Adult Grass", Age::Adult));
            assert!(open(&w, "KF Saria's House Front Yard Grass 1", Age::Child));
        }
    }

    #[test]
    fn checks_with_a_copy_for_each_age_stay_open_to_both() {
        let d: Data = Data::load().unwrap();
        let ages: BM<String, &'static str> = only(&d).unwrap();
        for n in ["KF Kokiri Sword Chest", "KF Outside Know it All House Pot 2", "LW Deku Scrub Grotto Rear"] {
            assert!(!ages.contains_key(n), "{n}");
        }
        assert_eq!(ages.get("KF Saria's Front Grass (Adult) 1"), Some(&ADULT));
        assert_eq!(ages.get("KF Saria's House Front Yard Grass 1"), Some(&CHILD));
    }
}
