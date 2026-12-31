use std::collections::BTreeSet as BS;

use super::card::{number_tag, OURS};
use super::{flag_switch, PREFIX};
use crate::ap::saved::int_row;
use crate::bfevfl::{Cont, Flow, Kind, Val};
use crate::bool_exp::tok;
use crate::byml::{Byml, Node};
use crate::dungeon_credit::{add_int, HOLDER};
use crate::error::{Error as E, Res};
use crate::flags::{hash_name, FlagList};
use crate::start_state::slot;

const OP_MORE: u64 = 19;
const OP_NUMBER: u64 = 16;
pub const EXP_END: &str = "_Exp";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tally {
    pub name: String,
    pub flags: Vec<String>,
    pub goal: Option<u16>,
}

pub fn flag_name(t: &Tally) -> String {
    format!("{OURS}Tally_{}", t.name)
}

pub fn tag(t: &Tally) -> Res<String> {
    number_tag(&flag_name(t))
}

pub fn goal_name(t: &Tally) -> Option<String> {
    t.goal.filter(|n| *n > 0).map(|_| format!("{}_Goal{EXP_END}", flag_name(t)))
}

pub fn goal_exp(t: &Tally) -> Option<(String, Vec<Node>)> {
    let below: u16 = t.goal?.checked_sub(1)?;
    let h: u64 = u64::from(hash_name(&flag_name(t)));
    Some((goal_name(t)?, vec![tok(OP_MORE, Some(h)), Node::Arr(vec![Node::U64(OP_NUMBER), Node::I32(i32::from(below))])]))
}

pub fn is_exp(flag: &str) -> bool {
    flag.ends_with(EXP_END)
}

pub fn fault(t: &Tally) -> Option<&'static str> {
    if t.name.is_empty() || t.flags.is_empty() {
        return Some("has a tally with no name or no flag");
    }
    if t.flags.iter().collect::<BS<&String>>().len() != t.flags.len() {
        return Some("has a tally that counts a flag twice");
    }
    t.goal.is_some_and(|n| usize::from(n) > t.flags.len()).then_some("has a tally with a goal above its flags")
}

pub fn add<'a>(y: &mut Byml, tallies: impl Iterator<Item = &'a Tally>) -> Res<usize> {
    let names: Vec<String> = tallies.map(flag_name).collect();
    if names.is_empty() {
        return Ok(0);
    }
    let l: FlagList = FlagList::from_byml(y)?;
    let ints: &mut Vec<Node> = y.root.get_mut("Data").and_then(|d| d.get_mut("Int")).and_then(Node::as_arr_mut).ok_or(E::Format("key log: the game data list has no Int table"))?;
    for n in &names {
        if l.by_hash(u64::from(hash_name(n))).is_some() {
            return Err(E::Msg(format!("key log: {n} clashes with a game flag")));
        }
        let mut r: Node = int_row(n);
        r.set("ResetTypeValue", Node::I32(0));
        r.set("SaveFileIndex", Node::I32(-1));
        ints.push(r);
    }
    Ok(names.len())
}

pub fn check(l: &FlagList, name: &str, flags: &[String]) -> Res<()> {
    for f in flags {
        let want: &str = if is_exp(f) { "BoolExp" } else { "Bool" };
        let got: Option<&str> = l.by_hash(u64::from(hash_name(f))).map(|x| x.ty.as_str());
        if got.is_some_and(|g| g != want) {
            return Err(E::Msg(format!("key log: {name} cannot read {f}, it is not a {want}")));
        }
    }
    Ok(())
}

pub fn recompute(f: &mut Flow, t: &Tally, mut next: u16) -> Res<u16> {
    let name: String = flag_name(t);
    let (a, zero): (u16, u16) = slot(f, HOLDER, "EventTriggerSetGameDataInt")?;
    let (_, plus): (u16, u16) = slot(f, HOLDER, "EventTriggerAddOrSubGameDataInt")?;
    for flag in t.flags.iter().rev() {
        let one: u16 = f.push_as(PREFIX, Kind::Action { next, actor: a, act: plus, params: Some(add_int(name.clone())) })?;
        next = flag_switch(f, flag.clone(), is_exp(flag), one, next)?;
    }
    let params: Cont = Cont { items: vec![("GameDataName".to_string(), Val::Str(name)), ("Index".to_string(), Val::Int(-1)), ("Value".to_string(), Val::Int(0))] };
    f.push_as(PREFIX, Kind::Action { next, actor: a, act: zero, params: Some(params) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(n: usize, goal: Option<u16>) -> Tally {
        Tally { name: "Test".to_string(), flags: (0..n).map(|i| format!("Flag_{i}")).collect(), goal }
    }

    #[test]
    fn feat_a_tally_names_its_number_and_a_goal_above_zero_names_a_formula() {
        let t: Tally = tally(6, Some(4));
        assert_eq!(flag_name(&t), "OOTRR_Tally_Test");
        assert_eq!(super::super::card::counters(&tag(&t).unwrap()).unwrap(), ["OOTRR_Tally_Test"]);
        let (name, toks): (String, Vec<Node>) = goal_exp(&t).unwrap();
        assert_eq!(name, "OOTRR_Tally_Test_Goal_Exp");
        assert_eq!(toks, [tok(19, Some(u64::from(hash_name("OOTRR_Tally_Test")))), Node::Arr(vec![Node::U64(16), Node::I32(3)])]);
        for goal in [None, Some(0)] {
            assert_eq!((goal_name(&tally(6, goal)), goal_exp(&tally(6, goal))), (None, None));
        }
    }

    #[test]
    fn a_tally_that_cannot_be_right_is_refused() {
        assert_eq!(fault(&tally(6, Some(6))), None);
        assert!(fault(&tally(6, Some(7))).unwrap().contains("above"));
        assert!(fault(&tally(0, None)).unwrap().contains("no flag"));
        assert!(fault(&Tally { name: String::new(), ..tally(1, None) }).unwrap().contains("no name"));
        let twin: Tally = Tally { flags: vec!["A".to_string(), "A".to_string()], ..tally(1, None) };
        assert!(fault(&twin).unwrap().contains("twice"));
    }
}
