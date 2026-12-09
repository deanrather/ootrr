use crate::byml::Node;
use crate::difficulty::{darklink, gerudo, knuckles};

pub fn base_of(g: &str) -> Option<&'static str> {
    knuckles::base_of(g).or_else(|| gerudo::base_of(g)).or_else(|| darklink::base_of(g))
}

pub fn origin(g: &str) -> &str {
    base_of(g).unwrap_or(g)
}

pub fn names() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = knuckles::copies();
    v.push(gerudo::CLASS);
    v.push(darklink::CLASS);
    v
}

pub fn shape(g: &str) -> Option<Vec<(String, Node)>> {
    if knuckles::base_of(g).is_some() {
        Some(knuckles::shape())
    } else if gerudo::base_of(g).is_some() {
        Some(gerudo::shape())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_copy_kind_names_its_base_and_its_placement_keys() {
        let all: Vec<&str> = names();
        assert_eq!(all.len(), 5);
        for c in &all {
            let b: &str = base_of(c).unwrap();
            assert_eq!(origin(c), b);
            assert_eq!(origin(b), b);
            assert_eq!(shape(c).is_some_and(|s| !s.is_empty()), *c != crate::difficulty::darklink::CLASS, "{c}");
        }
        assert_eq!(origin(crate::difficulty::darklink::CLASS), crate::difficulty::darklink::BASE);
        assert_eq!(origin(gerudo::CLASS), gerudo::BASE);
        assert_eq!(shape(gerudo::CLASS), Some(gerudo::shape()));
        assert_eq!(shape("Enemy_Wolfos"), None);
    }
}
