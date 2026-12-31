#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Tier {
    Key,
    Junk,
}

impl Tier {
    pub const ALL: [Self; 2] = [Self::Key, Self::Junk];

    pub fn of(key: bool) -> Self {
        if key { Self::Key } else { Self::Junk }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Key => "key",
            Self::Junk => "junk",
        }
    }

    pub fn code(self) -> char {
        match self {
            Self::Key => 'K',
            Self::Junk => 'J',
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Key => "Key",
            Self::Junk => "Junk",
        }
    }
}

pub const GROUPS: [(&str, &str, &str); 3] = [("pot", "Pots", "Shoulder"), ("crate", "Crates", "Crossbeam"), ("chest", "Chests", "Trim")];

pub const PARTS: usize = 2 * Tier::ALL.len() * GROUPS.len();

pub fn part_id(group: &str, tier: Tier, accent: bool) -> String {
    format!("container_{group}_{}_{}", tier.slug(), if accent { "accent" } else { "body" })
}

pub fn ids() -> impl Iterator<Item = (&'static str, Tier, bool, String)> {
    GROUPS.into_iter().flat_map(|(group, _, _)| Tier::ALL.into_iter().flat_map(move |tier| [false, true].map(|accent| (group, tier, accent, part_id(group, tier, accent)))))
}

pub fn is_part(id: &str) -> bool {
    ids().any(|(_, _, _, known)| known == id)
}

pub fn default_color(group: &str, tier: Tier, accent: bool) -> [u8; 3] {
    const IVORY: [u8; 3] = [255, 244, 211];
    const CHARCOAL: [u8; 3] = [54, 59, 68];
    const STEEL: [u8; 3] = [108, 112, 120];
    let pair: [[u8; 3]; 2] = match (group, tier) {
        ("crate", Tier::Key) => [[255, 196, 38], IVORY],
        ("crate", Tier::Junk) => [[170, 176, 186], CHARCOAL],
        ("chest", Tier::Key) => [[232, 158, 18], IVORY],
        ("chest", Tier::Junk) => [[112, 74, 46], STEEL],
        (_, Tier::Key) => [[232, 158, 18], IVORY],
        (_, Tier::Junk) => [[112, 74, 46], CHARCOAL],
    };
    pair[usize::from(accent)]
}

pub fn roll(style: super::Colors, seed: &str, id: &str) -> [u8; 3] {
    use crate::rng::Rng;
    if style == super::Colors::Shared {
        let base: [u8; 3] = super::roll(&mut Rng::from_text(&format!("{seed} colors shared")));
        super::shade_of(base, &mut Rng::from_text(&format!("{seed} colors shade {id}")))
    } else {
        super::part_roll(seed, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn feat_the_twelve_container_parts_are_unique_and_each_tier_has_its_own_default() {
        let found: BTreeSet<String> = ids().map(|(_, _, _, id)| id).collect();
        assert_eq!((found.len(), ids().count()), (PARTS, 12));
        for (group, tier, accent, id) in ids() {
            assert!(is_part(&id) && id == part_id(group, tier, accent), "{id}");
            assert_ne!(default_color(group, Tier::Key, accent), default_color(group, Tier::Junk, accent), "{id}");
            assert_ne!(default_color(group, tier, false), default_color(group, tier, true), "{id}");
        }
        assert!(found.contains("container_pot_key_body") && found.contains("container_chest_junk_accent"));
        assert!(!is_part("container_pot_major_body") && !is_part("container_pot_key_trim") && !is_part("hair"));
        assert_eq!((Tier::of(true), Tier::of(false)), (Tier::Key, Tier::Junk));
    }

    #[test]
    fn a_rolled_container_color_follows_its_seed_and_part() {
        for style in [crate::colors::Colors::Random, crate::colors::Colors::Shared] {
            assert_eq!(roll(style, "a", "container_pot_key_body"), roll(style, "a", "container_pot_key_body"));
            assert_ne!(roll(style, "a", "container_pot_key_body"), roll(style, "b", "container_pot_key_body"));
        }
    }
}
