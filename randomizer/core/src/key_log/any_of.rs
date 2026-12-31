use std::collections::BTreeSet as BS;

use super::card::{OP_EXP, OURS};
use super::tally::{is_exp, EXP_END};
use crate::bool_exp::{tok, OP_BOOL, OP_OR};
use crate::byml::Node;
use crate::flags::hash_name;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnyOf {
    pub name: String,
    pub flags: Vec<String>,
}

impl AnyOf {
    pub fn new(name: &str, flags: &[&str]) -> AnyOf {
        AnyOf { name: name.to_string(), flags: flags.iter().map(|f| f.to_string()).collect() }
    }

    pub fn exp(&self) -> (String, Vec<Node>) {
        let mut out: Vec<Node> = Vec::new();
        for (i, f) in self.flags.iter().enumerate() {
            out.push(tok(if is_exp(f) { OP_EXP } else { OP_BOOL }, Some(u64::from(hash_name(f)))));
            if i > 0 {
                out.push(tok(OP_OR, None));
            }
        }
        (self.name.clone(), out)
    }

    pub fn fault(&self) -> Option<&'static str> {
        if !self.name.starts_with(OURS) || !self.name.ends_with(EXP_END) {
            return Some("has a formula with a name that is not ours");
        }
        let own: BS<&String> = self.flags.iter().collect();
        (own.len() < 2 || own.len() != self.flags.len()).then_some("has a formula without two different flags")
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
    fn a_formula_with_a_foreign_name_or_without_two_different_flags_is_refused() {
        for name in ["Two_Exp", "OOTRR_Two"] {
            assert!(AnyOf::new(name, &["A", "B"]).fault().unwrap().contains("not ours"), "{name}");
        }
        for flags in [&[][..], &["A"], &["A", "A"], &["A", "B", "A"]] {
            assert!(AnyOf::new("OOTRR_Two_Exp", flags).fault().unwrap().contains("two different"), "{flags:?}");
        }
    }
}
