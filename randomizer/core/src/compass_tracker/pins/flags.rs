use std::collections::BTreeMap as BM;

use crate::ap::saved::add_bools_with;
use crate::bool_exp::{self as bx, tok, OP_AND, OP_BOOL, OP_NOT, OP_OR};
use crate::byml::{Byml, Node};
use crate::chest_slot as slot;
use crate::compass_tracker::pins::{count_flag, hide_flag, instance, show_flag, tally_flag, Pin, Plan, WHO};
use crate::compass_tracker::plan::CheckFlag as Cf;
use crate::error::{Error as E, Res};
use crate::flags::hash_name;

pub const DOOR_OPEN: &str = "IsChainLockDoorOpen";
pub const MOST_TERMS: usize = 26;
const MAP_TERMS: usize = 3;

fn read(name: &str) -> Node {
    tok(OP_BOOL, Some(u64::from(hash_name(name))))
}

fn done(f: &Cf) -> Option<Vec<Node>> {
    match f {
        Cf::Bool(n) => Some(vec![read(n)]),
        Cf::IntPositive(_) => None,
        Cf::Any(v) => {
            let mut out: Vec<Node> = Vec::new();
            for (i, x) in v.iter().enumerate() {
                out.extend(done(x)?);
                if i > 0 {
                    out.push(tok(OP_OR, None));
                }
            }
            (!out.is_empty()).then_some(out)
        }
    }
}

pub fn formula(p: &Pin) -> Option<Vec<Node>> {
    let mut out: Vec<Node> = vec![read(&p.compass)];
    out.extend(done(&p.flag)?);
    out.extend([tok(OP_NOT, None), tok(OP_AND, None)]);
    for s in &p.souls {
        out.extend([read(s), tok(OP_AND, None)]);
    }
    (out.len() + MAP_TERMS <= MOST_TERMS).then_some(out)
}

fn with_map(p: &Pin, owned: bool) -> Vec<Node> {
    let mut out: Vec<Node> = open(p);
    out.push(read(&p.map_flag));
    if !owned {
        out.push(tok(OP_NOT, None));
    }
    out.push(tok(OP_AND, None));
    out
}

fn open(p: &Pin) -> Vec<Node> {
    formula(p).unwrap_or_else(|| vec![read(&count_flag(p.id))])
}

pub fn patch(raw: &[u8], p: &Plan, doors: &[u64]) -> Res<Vec<u8>> {
    if p.spots.is_empty() {
        return Ok(raw.to_vec());
    }
    let mut y: Byml = Byml::parse(raw)?;
    let bools: Vec<(String, bool)> = p.jobs().into_iter().map(|j| (j.name(), !j.when_open())).collect();
    add_bools_with(&mut y, &bools)?;
    let ids: Vec<(u64, usize)> = p.spots.iter().filter(|s| s.floor.is_some()).map(|s| (instance(s), s.pin)).collect();
    let names: BM<u32, String> = slot::names_of(doors.iter().copied().chain(ids.iter().map(|x| x.0)));
    for (id, pin) in ids {
        if doors.contains(&id) || slot::flag_in(&y, DOOR_OPEN, id).is_some() {
            return Err(E::Msg(format!("{WHO}: the door number {id} is taken")));
        }
        slot::add_in(&mut y, DOOR_OPEN, id, hash_name(&hide_flag(pin)), &names)?;
    }
    let outside = p.shows().flat_map(|x| [(show_flag(x.id), with_map(x, true)), (tally_flag(x.id, false), with_map(x, false))]);
    let exps: Vec<(String, Vec<Node>)> = outside.chain(p.tallied().map(|x| (tally_flag(x.id, true), open(x)))).collect();
    bx::add(&mut y, &exps, WHO)?;
    y.write()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(flag: Cf, souls: usize) -> Pin {
        Pin { id: 0, loc: "x".to_string(), compass: "C".to_string(), map_flag: "M".to_string(), flag, souls: (0..souls).map(|i| format!("S{i}")).collect(), key: false, chest: false }
    }

    fn run(v: &[Node], on: &[&str]) -> bool {
        let mut st: Vec<bool> = Vec::new();
        for t in v {
            let a: &[Node] = t.as_arr().unwrap();
            let Node::U64(op) = a[0] else { panic!("{t:?}") };
            match op {
                OP_BOOL => st.push(on.iter().any(|n| a[1] == Node::U64(u64::from(hash_name(n))))),
                OP_NOT => {
                    let x: bool = st.pop().unwrap();
                    st.push(!x);
                }
                _ => {
                    let (x, z): (bool, bool) = (st.pop().unwrap(), st.pop().unwrap());
                    st.push(if op == OP_AND { x && z } else { x || z });
                }
            }
        }
        assert_eq!(st.len(), 1);
        st[0]
    }

    #[test]
    fn feat_a_pin_shows_only_with_the_compass_every_soul_and_an_open_check() {
        let any: Cf = Cf::Any(vec![Cf::Bool("A".to_string()), Cf::Bool("B".to_string())]);
        let v: Vec<Node> = formula(&pin(any, 2)).unwrap();
        assert!(run(&v, &["C", "S0", "S1"]));
        for on in [vec!["S0", "S1"], vec!["C", "S0"], vec!["C", "S1"], vec!["C", "S0", "S1", "A"], vec!["C", "S0", "S1", "B"], vec![]] {
            assert!(!run(&v, &on), "{on:?}");
        }
    }

    #[test]
    fn feat_a_counter_or_a_long_formula_goes_through_the_map_graph() {
        assert!(formula(&pin(Cf::IntPositive("N".to_string()), 0)).is_none());
        assert!(formula(&pin(Cf::Any(vec![Cf::Bool("A".to_string()), Cf::IntPositive("N".to_string())]), 0)).is_none());
        let most: Pin = pin(Cf::Bool("A".to_string()), 9);
        assert!(formula(&most).is_some() && with_map(&most, false).len() <= MOST_TERMS);
        assert!(formula(&pin(Cf::Bool("A".to_string()), 10)).is_none());
    }

    #[test]
    fn feat_the_map_turns_the_counter_row_into_the_pin_and_never_leaves_both() {
        for p in [pin(Cf::Bool("A".to_string()), 0), pin(Cf::IntPositive("N".to_string()), 0)] {
            let open: [&str; 2] = ["C", "Ootrr_PinCount_0000"];
            for (on, want) in [(vec![], (false, true)), (vec!["M"], (true, false))] {
                let all: Vec<&str> = open.into_iter().chain(on).collect();
                assert_eq!((run(&with_map(&p, true), &all), run(&with_map(&p, false), &all)), want);
            }
            assert!(!run(&with_map(&p, true), &["M"]) && !run(&with_map(&p, false), &[]));
        }
    }
}
