use super::card::OURS;
use super::tally::EXP_END;
use crate::bool_exp::tok;
use crate::byml::Node;
use crate::flags::hash_name;

const OP_MORE: u64 = 19;
const OP_NUMBER: u64 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtLeast {
    pub name: String,
    pub int: String,
    pub n: u16,
}

impl AtLeast {
    pub fn new(name: &str, int: &str, n: u16) -> AtLeast {
        AtLeast { name: name.to_string(), int: int.to_string(), n }
    }

    pub fn exp(&self) -> (String, Vec<Node>) {
        let below: i32 = i32::from(self.n) - 1;
        let h: u64 = u64::from(hash_name(&self.int));
        (self.name.clone(), vec![tok(OP_MORE, Some(h)), Node::Arr(vec![Node::U64(OP_NUMBER), Node::I32(below)])])
    }

    pub fn fault(&self) -> Option<&'static str> {
        if !self.name.starts_with(OURS) || !self.name.ends_with(EXP_END) {
            return Some("has a threshold with a name that is not ours");
        }
        (self.n == 0 || self.int.is_empty()).then_some("has a threshold with no number to reach")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_a_threshold_asks_for_more_than_one_below_its_number() {
        let a: AtLeast = AtLeast::new("OOTRR_Enough_Exp", "Count", 20);
        let want: Vec<Node> = vec![tok(19, Some(u64::from(hash_name("Count")))), Node::Arr(vec![Node::U64(16), Node::I32(19)])];
        assert_eq!(a.exp(), ("OOTRR_Enough_Exp".to_string(), want));
        assert_eq!(a.fault(), None);
    }

    #[test]
    fn a_threshold_with_a_foreign_name_or_nothing_to_reach_is_refused() {
        for name in ["Enough_Exp", "OOTRR_Enough"] {
            assert!(AtLeast::new(name, "Count", 1).fault().unwrap().contains("not ours"), "{name}");
        }
        for (int, n) in [("Count", 0), ("", 1)] {
            assert!(AtLeast::new("OOTRR_Enough_Exp", int, n).fault().unwrap().contains("no number"), "{int} {n}");
        }
    }
}
