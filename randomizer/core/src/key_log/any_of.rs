use std::collections::BTreeSet as BS;

use super::card::{OP_EXP, OURS};
use super::tally::{is_exp, EXP_END};
use crate::bool_exp::{tok, OP_AND, OP_BOOL, OP_NOT, OP_OR};
use crate::byml::Node;
use crate::flags::hash_name;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnyOf {
    pub name: String,
    pub flags: Vec<String>,
    pub unset: Vec<String>,
    pub and: bool,
}

impl AnyOf {
    pub fn new(name: &str, flags: &[&str]) -> AnyOf {
        AnyOf { name: name.to_string(), flags: flags.iter().map(|f| f.to_string()).collect(), unset: Vec::new(), and: false }
    }

    pub fn all(name: &str, flags: &[&str]) -> AnyOf {
        AnyOf { and: true, ..AnyOf::new(name, flags) }
    }

    pub fn reads(&self) -> Vec<String> {
        self.flags.iter().chain(&self.unset).cloned().collect()
    }

    pub fn exp(&self) -> (String, Vec<Node>) {
        let mut out: Vec<Node> = Vec::new();
        for (i, f) in self.reads().iter().enumerate() {
            out.push(tok(if is_exp(f) { OP_EXP } else { OP_BOOL }, Some(u64::from(hash_name(f)))));
            if i >= self.flags.len() {
                out.push(tok(OP_NOT, None));
            }
            if i > 0 {
                out.push(tok(if self.and { OP_AND } else { OP_OR }, None));
            }
        }
        (self.name.clone(), out)
    }

    pub fn fault(&self) -> Option<&'static str> {
        if !self.name.starts_with(OURS) || !self.name.ends_with(EXP_END) {
            return Some("has a formula with a name that is not ours");
        }
        let all: Vec<String> = self.reads();
        let own: BS<&String> = all.iter().collect();
        (own.len() < 2 || own.len() != all.len()).then_some("has a formula without two different flags")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_a_formula_joins_each_flag_with_or_and_reads_a_formula_with_its_own_op() {
        let read = |op: u64, f: &str| -> Node { tok(op, Some(u64::from(hash_name(f)))) };
        let or: Node = tok(OP_OR, None);
        let two: AnyOf = AnyOf::new("OOTRR_Two_Exp", &["A", "B"]);
        assert_eq!(two.exp(), ("OOTRR_Two_Exp".to_string(), vec![read(0, "A"), read(0, "B"), or.clone()]));
        let three: AnyOf = AnyOf::new("OOTRR_Three_Exp", &["A", "B_Exp", "C"]);
        assert_eq!(three.exp().1, [read(0, "A"), read(10, "B_Exp"), or.clone(), read(0, "C"), or]);
        let kills: AnyOf = AnyOf::new("OOTRR_Kills_Exp", &["HaveDefeatedEnemy_A", "HaveDefeatedEnemy_B"]);
        assert_eq!(kills.exp().1, [read(10, "HaveDefeatedEnemy_A"), read(10, "HaveDefeatedEnemy_B"), tok(OP_OR, None)]);
        assert_eq!((two.fault(), three.fault()), (None, None));
    }

    #[test]
    fn feat_a_formula_reads_an_unset_flag_with_not() {
        let read = |f: &str| -> Node { tok(0, Some(u64::from(hash_name(f)))) };
        let mixed: AnyOf = AnyOf { unset: vec!["B".to_string()], ..AnyOf::new("OOTRR_Mixed_Exp", &["A"]) };
        assert_eq!(mixed.exp().1, [read("A"), read("B"), tok(OP_NOT, None), tok(OP_OR, None)]);
        assert_eq!((mixed.reads(), mixed.fault()), (vec!["A".to_string(), "B".to_string()], None));
        let same: AnyOf = AnyOf { unset: vec!["A".to_string()], ..AnyOf::new("OOTRR_Same_Exp", &["A"]) };
        assert!(same.fault().unwrap().contains("two different"));
    }

    #[test]
    fn a_formula_with_a_foreign_name_or_without_two_different_flags_is_refused() {
        for name in ["Two_Exp", "OOTRR_Two"] {
            assert!(AnyOf::new(name, &["A", "B"]).fault().unwrap().contains("not ours"), "{name}");
        }
        for flags in [&[][..], &["A"], &["A", "A"], &["A", "B", "A"]] {
            assert!(AnyOf::new("OOTRR_Two_Exp", flags).fault().unwrap().contains("two different"), "{flags:?}");
        }
    }
}
