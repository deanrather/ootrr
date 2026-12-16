use std::collections::{BTreeMap as BM, HashSet as HS};

use crate::difficulty::Regate;
use crate::enemy_rando::data::Age as Ag;
use crate::error::{Error as E, Res};
use crate::logic_json::Json;
use crate::search::Search;
use crate::slice::enemy_rules::Term;
use crate::world::{LocId, Placement, Spec, World};

pub(crate) const DRAWS: u32 = 20;
const PROBE: &str = "Enemy gate check ";

fn rule(t: &Term) -> String {
    match t.age {
        Ag::Child => format!("is_child and ({})", t.term),
        Ag::Adult => format!("is_adult and ({})", t.term),
        Ag::Both => t.term.clone(),
    }
}

pub(crate) fn probe(s: &mut Spec, terms: &[Term]) -> Res<()> {
    let root: String = s.root.clone();
    let rows: Vec<(String, Json)> = terms.iter().map(|t| (format!("{PROBE}{}", t.gate), Json::Str(rule(t)))).collect();
    for f in s.regions.iter_mut() {
        let Json::Arr(regions) = f else {
            continue;
        };
        for r in regions.iter_mut() {
            let Json::Obj(fields) = r else {
                continue;
            };
            if !fields.iter().any(|(k, v)| k == "region_name" && v.as_str() == Some(root.as_str())) {
                continue;
            }
            match fields.iter_mut().find(|(k, _)| k == "locations") {
                Some((_, Json::Obj(o))) => o.extend(rows),
                Some(_) => return Err(E::Msg(format!("enemy gate check: the locations of {root} are not an object"))),
                None => fields.push(("locations".to_string(), Json::Obj(rows))),
            }
            return Ok(());
        }
    }
    Err(E::Msg(format!("enemy gate check: no region {root}")))
}

pub(crate) fn bad(w: &World, pw: &World, gates: &[String], vanilla: &Placement, base: &Placement, free: &[LocId]) -> Vec<String> {
    let shuffled: HS<LocId> = free.iter().copied().collect();
    let mut fixed: Placement = Placement::new(pw.locs.len());
    let mut s: Search = Search::new(pw);
    let named = |i: Option<usize>| i.and_then(|i| pw.item(&w.items.names[i]));
    for l in 0..w.locs.len() {
        if shuffled.contains(&l) {
            if let Some(i) = named(base.get(l)) {
                s.add(i, 1);
            }
        } else if let (Some(i), Some(x)) = (named(vanilla.get(l)), pw.loc(&w.locs[l].name)) {
            fixed.put(x, i);
        }
    }
    s.settle(&fixed, true);
    gates.iter().filter(|g| pw.loc(&format!("{PROBE}{g}")).is_none_or(|l| !s.loc_access(l))).cloned().collect()
}

pub(crate) fn next(old: &BM<String, Regate>, bad: &[String], can: &dyn Fn(&str) -> bool) -> BM<String, Regate> {
    let mut out: BM<String, Regate> = old.clone();
    for g in bad {
        let n: u32 = match old.get(g) {
            Some(Regate::Draw(n)) => *n,
            _ => 0,
        };
        out.insert(g.clone(), if can(g) && n < DRAWS { Regate::Draw(n + 1) } else { Regate::Out });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELPERS: &str = r#"{"is_child": "age == 'child'", "is_adult": "age == 'adult'"}"#;

    fn world(regions: &str, terms: &[Term]) -> World {
        let mut s: Spec = Spec::new();
        for n in ["Sword", "Bow", "Gem"] {
            s.add_item(n, true, 1);
        }
        s.settings.set_str("starting_age", "child");
        s.add_helpers(HELPERS).unwrap();
        s.add_regions(regions).unwrap();
        probe(&mut s, terms).unwrap();
        World::build(&s).unwrap()
    }

    fn term(gate: &str, rule: &str, age: Ag) -> Term {
        Term { gate: gate.to_string(), term: rule.to_string(), locations: Vec::new(), exits: Vec::new(), age }
    }

    fn put(w: &World, pairs: &[(&str, &str)]) -> Placement {
        let mut p: Placement = Placement::new(w.locs.len());
        for (l, i) in pairs {
            p.put(w.loc(l).unwrap(), w.item(i).unwrap());
        }
        p
    }

    fn locs(w: &World, names: &[&str]) -> Vec<LocId> {
        names.iter().map(|n| w.loc(n).unwrap()).collect()
    }

    const ONE: &str = r#"[
        {"region_name": "Root", "exits": {"Field": "True"}},
        {"region_name": "Field", "locations": {"Field Chest": "True"}, "exits": {"Behind": "is_child and Sword"}},
        {"region_name": "Behind", "locations": {"Sword Chest": "True"}}
    ]"#;

    const TWO: &str = r#"[
        {"region_name": "Root", "exits": {"Field": "True"}},
        {"region_name": "Field", "locations": {"Field Chest": "True"}, "exits": {"West": "is_child and Sword", "East": "is_child and Bow"}},
        {"region_name": "West", "locations": {"Bow Chest": "True"}},
        {"region_name": "East", "locations": {"Sword Chest": "True"}}
    ]"#;

    #[test]
    fn feat_a_fixed_item_behind_the_only_gate_it_opens_makes_that_gate_bad_and_a_shuffled_one_does_not() {
        let ts: Vec<Term> = vec![term("extra/gate_01", "Sword", Ag::Child)];
        let w: World = world(ONE, &ts);
        let vanilla: Placement = put(&w, &[("Sword Chest", "Sword"), ("Field Chest", "Gem")]);
        let gates: Vec<String> = vec!["extra/gate_01".to_string()];
        let fixed: Vec<String> = bad(&w, &w, &gates, &vanilla, &vanilla, &locs(&w, &["Field Chest"]));
        println!("sword fixed behind its gate: {fixed:?}");
        assert_eq!(fixed, gates);
        let base: Placement = put(&w, &[("Sword Chest", "Gem"), ("Field Chest", "Sword")]);
        let moved: Vec<String> = bad(&w, &w, &gates, &vanilla, &base, &locs(&w, &["Field Chest", "Sword Chest"]));
        println!("sword shuffled: {moved:?}");
        assert!(moved.is_empty());
    }

    #[test]
    fn feat_two_gates_that_block_each_other_are_both_bad() {
        let ts: Vec<Term> = vec![term("extra/gate_01", "Sword", Ag::Child), term("extra/gate_02", "Bow", Ag::Child)];
        let w: World = world(TWO, &ts);
        let vanilla: Placement = put(&w, &[("Sword Chest", "Sword"), ("Bow Chest", "Bow"), ("Field Chest", "Gem")]);
        let gates: Vec<String> = vec!["extra/gate_01".to_string(), "extra/gate_02".to_string()];
        let both: Vec<String> = bad(&w, &w, &gates, &vanilla, &vanilla, &locs(&w, &["Field Chest"]));
        println!("each item behind the other's gate: {both:?}");
        assert_eq!(both, gates);
        let base: Placement = put(&w, &[("Sword Chest", "Sword"), ("Bow Chest", "Bow"), ("Field Chest", "Bow")]);
        let one: Vec<String> = bad(&w, &w, &gates, &vanilla, &base, &locs(&w, &["Field Chest"]));
        println!("the bow shuffled into the field: {one:?}");
        assert!(one.is_empty());
    }

    #[test]
    fn feat_a_bad_gate_is_drawn_again_up_to_twenty_times_then_left_out() {
        let g: String = "extra/gate_01".to_string();
        let mut r: BM<String, Regate> = BM::new();
        for n in 1..=DRAWS {
            r = next(&r, std::slice::from_ref(&g), &|_| true);
            assert_eq!(r.get(&g), Some(&Regate::Draw(n)));
        }
        assert_eq!(next(&r, std::slice::from_ref(&g), &|_| true).get(&g), Some(&Regate::Out));
        assert_eq!(next(&BM::new(), std::slice::from_ref(&g), &|_| false).get(&g), Some(&Regate::Out));
        let other: BM<String, Regate> = BM::from([("extra/gate_02".to_string(), Regate::Draw(3))]);
        let kept: BM<String, Regate> = next(&other, std::slice::from_ref(&g), &|_| true);
        assert_eq!(kept.get("extra/gate_02"), Some(&Regate::Draw(3)));
        assert!(!kept.values().any(|v| *v == Regate::Draw(0)));
    }
}
