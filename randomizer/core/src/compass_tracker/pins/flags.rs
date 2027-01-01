use std::collections::BTreeMap as BM;

use crate::ap::saved::add_bools_with;
use crate::bool_exp::{self as bx, tok, OP_AND, OP_BOOL, OP_NOT, OP_OR};
use crate::byml::{Byml, Node};
use crate::chest_slot as slot;
use crate::compass_tracker::pins::{hide_flag, instance, show_flag, Pin, Plan, WHO};
use crate::compass_tracker::plan::CheckFlag as Cf;
use crate::error::{Error as E, Res};
use crate::flags::hash_name;

pub const DOOR_OPEN: &str = "IsChainLockDoorOpen";
pub const MOST_TERMS: usize = 26;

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
    (out.len() <= MOST_TERMS).then_some(out)
}

pub fn patch(raw: &[u8], p: &Plan, doors: &[u64]) -> Res<Vec<u8>> {
    if p.spots.is_empty() {
        return Ok(raw.to_vec());
    }
    let mut y: Byml = Byml::parse(raw)?;
    let hides: Vec<(String, bool)> = p.hides().map(|x| (hide_flag(x.id), true)).collect();
    add_bools_with(&mut y, &hides)?;
    let ids: Vec<(u64, usize)> = p.spots.iter().filter(|s| s.floor.is_some()).map(|s| (instance(s), s.pin)).collect();
    let names: BM<u32, String> = slot::names_of(doors.iter().copied().chain(ids.iter().map(|x| x.0)));
    for (id, pin) in ids {
        if doors.contains(&id) || slot::flag_in(&y, DOOR_OPEN, id).is_some() {
            return Err(E::Msg(format!("{WHO}: the door number {id} is taken")));
        }
        slot::add_in(&mut y, DOOR_OPEN, id, hash_name(&hide_flag(pin)), &names)?;
    }
    let exps: Vec<(String, Vec<Node>)> = p.shows().map(|x| (show_flag(x.id), formula(x).unwrap_or_else(|| vec![read(&hide_flag(x.id)), tok(OP_NOT, None)]))).collect();
    bx::add(&mut y, &exps, WHO)?;
    y.write()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(flag: Cf, souls: usize) -> Pin {
        Pin { id: 0, loc: "x".to_string(), compass: "C".to_string(), flag, souls: (0..souls).map(|i| format!("S{i}")).collect(), key: false }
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
        assert_eq!(formula(&pin(Cf::Bool("A".to_string()), 11)).unwrap().len(), MOST_TERMS);
        assert!(formula(&pin(Cf::Bool("A".to_string()), 12)).is_none());
    }
}
