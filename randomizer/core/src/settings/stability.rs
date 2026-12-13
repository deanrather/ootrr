use std::fmt;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Minor {
    pub major: u16,
    pub minor: u16,
}

pub const ZERO: Minor = Minor { major: 0, minor: 0 };
pub const ONE: Minor = Minor { major: 1, minor: 0 };

fn number(s: &str) -> Option<u16> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

impl Minor {
    pub const fn new(major: u16, minor: u16) -> Minor {
        Minor { major, minor }
    }

    pub fn parse(s: &str) -> Option<Minor> {
        let (a, b): (&str, &str) = s.split_once('.')?;
        Some(Minor { major: number(a)?, minor: number(b)? })
    }

    pub fn from_version(s: &str) -> Option<Minor> {
        let nums: Vec<u16> = s.split('.').map(number).collect::<Option<Vec<u16>>>()?;
        match nums.as_slice() {
            [major, minor, ..] => Some(Minor { major: *major, minor: *minor }),
            _ => None,
        }
    }
}

impl fmt::Display for Minor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Freshness {
    New,
    Updated,
    Plain,
}

impl Freshness {
    pub fn as_str(self) -> &'static str {
        match self {
            Freshness::New => "new",
            Freshness::Updated => "updated",
            Freshness::Plain => "plain",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Channel {
    Nightly,
    Stable,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Nightly => "nightly",
            Channel::Stable => "stable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StabilityMeta {
    pub created: Minor,
    pub updated: Minor,
    pub certified: Option<Minor>,
    pub note: String,
}

impl StabilityMeta {
    pub fn is_stable(&self) -> bool {
        self.certified.is_some_and(|c| c >= self.updated)
    }

    pub fn needs_recert(&self) -> bool {
        self.certified.is_some_and(|c| c < self.updated)
    }

    pub fn freshness(&self, current: Minor) -> Freshness {
        if self.created >= current {
            Freshness::New
        } else if self.updated >= current {
            Freshness::Updated
        } else {
            Freshness::Plain
        }
    }

    pub fn badge(&self, current: Minor) -> &'static str {
        match (self.freshness(current), self.is_stable()) {
            (Freshness::Plain, true) => "none",
            (Freshness::New, true) => "new",
            (Freshness::Updated, true) => "updated",
            (Freshness::New, false) => "new_experimental",
            (Freshness::Updated, false) => "updated_experimental",
            (Freshness::Plain, false) => "experimental",
        }
    }
}

fn clean_prerelease(pre: &str) -> bool {
    !pre.is_empty() && pre.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

pub fn parse_build_version(pkg_version: &str, target_minor: &str, channel_override: Option<&str>) -> (Minor, Channel) {
    let fallback: (Minor, Channel) = (ZERO, Channel::Nightly);
    let full: &str = pkg_version.trim();
    let bare: &str = full.split_once('+').map_or(full, |(v, _)| v);
    let (core, pre): (&str, Option<&str>) = match bare.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (bare, None),
    };
    if pre.is_some_and(|p| !clean_prerelease(p)) {
        return fallback;
    }
    let Some(pkg) = Minor::from_version(core) else {
        return fallback;
    };
    let Some(target) = Minor::from_version(target_minor.trim()) else {
        return fallback;
    };
    let forced: bool = channel_override.is_some_and(|c| c.trim() == "stable");
    let release: bool = pre.is_none() && pkg >= target && pkg >= ONE;
    let channel: Channel = if forced || release { Channel::Stable } else { Channel::Nightly };
    (pkg.max(target), channel)
}

pub fn hides_unstable(channel: Channel, current: Minor) -> bool {
    channel == Channel::Stable && current >= ONE
}

static BUILD: OnceLock<(Minor, Channel)> = OnceLock::new();

pub fn build_info() -> (Minor, Channel) {
    *BUILD.get_or_init(|| parse_build_version(env!("CARGO_PKG_VERSION"), env!("OOTRR_TARGET_MINOR"), option_env!("OOTRR_CHANNEL")))
}

pub fn target_minor() -> Minor {
    build_info().0
}

pub fn channel() -> Channel {
    build_info().1
}

#[cfg(test)]
mod tests {
    use super::*;

    const V09: Minor = Minor::new(0, 9);
    const V10: Minor = Minor::new(1, 0);
    const V11: Minor = Minor::new(1, 1);

    fn meta(created: Minor, updated: Minor, certified: Option<Minor>) -> StabilityMeta {
        StabilityMeta { created, updated, certified, note: String::new() }
    }

    #[test]
    fn strict_minor_parsing_takes_only_major_dot_minor() {
        assert_eq!(Minor::parse("1.0"), Some(V10));
        assert_eq!(Minor::parse("0.9"), Some(V09));
        assert_eq!(Minor::parse("1.10"), Some(Minor::new(1, 10)));
        for bad in ["", "1", "1.", ".1", "1.0.0", "+1.0", "1.+0", " 1.0", "1.0 ", "a.b", "1.x", "70000.0", "-1.0"] {
            assert_eq!(Minor::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn version_minor_parsing_drops_the_patch() {
        assert_eq!(Minor::from_version("1.0.1"), Some(V10));
        assert_eq!(Minor::from_version("1.1"), Some(V11));
        assert_eq!(Minor::from_version("0.9.0.4"), Some(V09));
        for bad in ["", "1", "1..0", "1.0.x", "v1.0.0"] {
            assert_eq!(Minor::from_version(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn minors_print_and_order_by_number() {
        assert_eq!(V09.to_string(), "0.9");
        assert_eq!(Minor::new(1, 10).to_string(), "1.10");
        assert_eq!(Minor::parse(&V11.to_string()), Some(V11));
        assert!(V09 < V10 && V10 < V11);
        assert!(Minor::new(1, 2) < Minor::new(1, 10));
        assert!(Minor::new(0, 99) < V10);
    }

    #[test]
    fn every_build_version_format_resolves_its_minor_and_channel() {
        let cases: [(&str, &str, Minor, Channel); 13] = [
            ("0.9.0", "1.0", V10, Channel::Nightly),
            ("1.0.0", "1.0", V10, Channel::Stable),
            ("1.0.1", "1.0", V10, Channel::Stable),
            ("1.0.0-nightly.20261213", "1.0", V10, Channel::Nightly),
            ("1.0.0-nightly.20261213.1", "1.0", V10, Channel::Nightly),
            ("1.0.0-nightly.20261213.5.g1a2b3c4", "1.0", V10, Channel::Nightly),
            ("0.9.0", "0.9", V09, Channel::Nightly),
            ("1.1.0", "1.0", V11, Channel::Stable),
            ("1.1.0", "1.1", V11, Channel::Stable),
            ("1.0.0", "1.1", V11, Channel::Nightly),
            ("1.0.0", "1.0.0", V10, Channel::Stable),
            ("1.0.0+build.7", "1.0", V10, Channel::Stable),
            ("1.1.0-nightly.20270101.2", "1.1", V11, Channel::Nightly),
        ];
        for (pkg, target, minor, channel) in cases {
            assert_eq!(parse_build_version(pkg, target, None), (minor, channel), "{pkg} {target}");
        }
    }

    #[test]
    fn the_stable_override_forces_the_stable_channel_and_nothing_else_does() {
        assert_eq!(parse_build_version("1.0.0-nightly.20261213.1", "1.0", Some("stable")), (V10, Channel::Stable));
        assert_eq!(parse_build_version("1.0.0-nightly.20261213.5.g1a2b3c4", "1.0", Some("stable")), (V10, Channel::Stable));
        assert_eq!(parse_build_version("0.9.0", "1.0", Some("stable")), (V10, Channel::Stable));
        assert_eq!(parse_build_version("1.0.0-nightly.20261213", "1.0", Some("nightly")), (V10, Channel::Nightly));
        assert_eq!(parse_build_version("1.0.0-nightly.20261213", "1.0", Some("")), (V10, Channel::Nightly));
        assert_eq!(parse_build_version("1.0.0-nightly.20261213", "1.0", Some("Stable")), (V10, Channel::Nightly));
        assert_eq!(parse_build_version("1.0.0", "1.0", Some("nightly")), (V10, Channel::Stable));
    }

    #[test]
    fn junk_versions_fall_back_to_nightly_zero_without_panicking() {
        let fallback: (Minor, Channel) = (ZERO, Channel::Nightly);
        let cases: [(&str, &str); 12] = [
            ("", "1.0"),
            ("abc", "1.0"),
            ("1", "1.0"),
            ("1.x.0", "1.0"),
            ("1.0.0-", "1.0"),
            ("-nightly", "1.0"),
            ("1.0.0-night ly", "1.0"),
            ("99999.0.0", "1.0"),
            ("1.0.0", ""),
            ("1.0.0", "junk"),
            ("1.0.0", "1"),
            ("\u{1F600}", "\u{1F600}"),
        ];
        for (pkg, target) in cases {
            assert_eq!(parse_build_version(pkg, target, None), fallback, "{pkg:?} {target:?}");
            assert_eq!(parse_build_version(pkg, target, Some("stable")), fallback, "{pkg:?} {target:?}");
        }
    }

    #[test]
    fn the_six_states_follow_the_badge_matrix_at_each_minor() {
        let rows: [(&str, StabilityMeta, [&str; 3]); 6] = [
            ("plain_stable", meta(V09, V09, Some(V09)), ["new", "none", "none"]),
            ("new_stable", meta(V10, V10, Some(V10)), ["new", "new", "none"]),
            ("updated_stable", meta(V09, V10, Some(V10)), ["new", "updated", "none"]),
            ("new_unstable", meta(V10, V10, None), ["new_experimental", "new_experimental", "experimental"]),
            ("updated_unstable", meta(V09, V10, Some(V09)), ["new_experimental", "updated_experimental", "experimental"]),
            ("plain_unstable", meta(V09, V09, None), ["new_experimental", "experimental", "experimental"]),
        ];
        for (name, m, want) in &rows {
            for (current, badge) in [V09, V10, V11].iter().zip(want.iter()) {
                assert_eq!(m.badge(*current), *badge, "{name} at {current}");
            }
        }
        let at_one: Vec<&str> = rows.iter().map(|(_, m, _)| m.badge(V10)).collect();
        assert_eq!(at_one, ["none", "new", "updated", "new_experimental", "updated_experimental", "experimental"]);
        let states: Vec<(Freshness, bool)> = rows.iter().map(|(_, m, _)| (m.freshness(V10), m.is_stable())).collect();
        assert_eq!(
            states,
            [(Freshness::Plain, true), (Freshness::New, true), (Freshness::Updated, true), (Freshness::New, false), (Freshness::Updated, false), (Freshness::Plain, false)]
        );
        for (name, m, _) in &rows {
            for current in [V09, V10, V11] {
                let plain_stable: bool = m.freshness(current) == Freshness::Plain && m.is_stable();
                assert_eq!(m.badge(current) == "none", plain_stable, "{name} at {current}");
            }
        }
    }

    #[test]
    fn freshness_compares_created_and_updated_against_the_current_minor() {
        let m: StabilityMeta = meta(V09, V10, Some(V10));
        assert_eq!(m.freshness(V09), Freshness::New);
        assert_eq!(m.freshness(V10), Freshness::Updated);
        assert_eq!(m.freshness(V11), Freshness::Plain);
        assert_eq!(meta(V11, V11, None).freshness(V10), Freshness::New);
        assert_eq!(Freshness::Updated.as_str(), "updated");
        assert_eq!(Channel::Stable.as_str(), "stable");
        assert_eq!(Channel::Nightly.as_str(), "nightly");
    }

    #[test]
    fn a_patch_release_keeps_its_minor_badges_and_the_next_minor_clears_them() {
        let new: StabilityMeta = meta(V10, V10, Some(V10));
        let updated: StabilityMeta = meta(V09, V10, Some(V10));
        let unstable: StabilityMeta = meta(V10, V10, None);
        let (patch, _): (Minor, Channel) = parse_build_version("1.0.1", "1.0", None);
        assert_eq!(patch, V10);
        assert_eq!(new.badge(patch), "new");
        assert_eq!(updated.badge(patch), "updated");
        assert_eq!(unstable.badge(patch), "new_experimental");
        for (pkg, target) in [("1.1.0", "1.1"), ("1.1.0", "1.0"), ("1.1.0-nightly.20270101.1", "1.1")] {
            let (next, _): (Minor, Channel) = parse_build_version(pkg, target, None);
            assert_eq!(next, V11, "{pkg} {target}");
            assert_eq!(new.badge(next), "none", "{pkg}");
            assert_eq!(updated.badge(next), "none", "{pkg}");
            assert_eq!(unstable.badge(next), "experimental", "{pkg}");
        }
    }

    #[test]
    fn recertification_is_needed_only_when_certified_trails_updated() {
        let cases: [(Option<Minor>, Minor, bool, bool); 5] = [
            (None, V10, false, false),
            (Some(V09), V10, true, false),
            (Some(V10), V10, false, true),
            (Some(V11), V10, false, true),
            (Some(V10), V11, true, false),
        ];
        for (certified, updated, recert, stable) in cases {
            let m: StabilityMeta = meta(V09, updated, certified);
            assert_eq!(m.needs_recert(), recert, "{certified:?} {updated}");
            assert_eq!(m.is_stable(), stable, "{certified:?} {updated}");
        }
    }

    #[test]
    fn only_stable_builds_from_one_point_zero_hide_unstable_settings() {
        assert!(hides_unstable(Channel::Stable, V10));
        assert!(hides_unstable(Channel::Stable, V11));
        assert!(hides_unstable(Channel::Stable, Minor::new(2, 0)));
        assert!(!hides_unstable(Channel::Stable, V09));
        assert!(!hides_unstable(Channel::Stable, ZERO));
        assert!(!hides_unstable(Channel::Nightly, V10));
        assert!(!hides_unstable(Channel::Nightly, V11));
        assert!(!hides_unstable(Channel::Nightly, V09));
        let (m, c): (Minor, Channel) = parse_build_version("1.0.0-nightly.20261213.5.g1a2b3c4", "1.0", None);
        assert!(!hides_unstable(c, m));
        let (m, c): (Minor, Channel) = parse_build_version("1.0.0", "1.0", None);
        assert!(hides_unstable(c, m));
        let (m, c): (Minor, Channel) = parse_build_version("0.9.0", "1.0", Some("stable"));
        assert!(hides_unstable(c, m));
    }
}
