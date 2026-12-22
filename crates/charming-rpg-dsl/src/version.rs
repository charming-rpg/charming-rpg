//! Least versions, for a scenario's `min_system_version` (see Scenarios in
//! DSL.md): `"1.4.0"` for that version or any later one, or `"^1.4.0"` for
//! one which is also below the next version semver says may break it, as
//! Cargo means `^`.

use semver::{Version, VersionReq};

#[derive(Debug, Clone, PartialEq)]
pub struct Least {
    least: Version,
    /// Set for `^`.
    caret: Option<VersionReq>,
}

impl Least {
    /// Reads `1.4.0` or `^1.4.0`, with all three numbers. `None` for
    /// anything else, e.g. `1.4`, `~1.4.0` or `>= 1.4.0`.
    pub fn parse(text: &str) -> Option<Least> {
        let (caret, version) = match text.strip_prefix('^') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let least = Version::parse(version).ok()?;
        let caret = if caret {
            Some(VersionReq::parse(&format!("^{least}")).ok()?)
        } else {
            None
        };
        Some(Least { least, caret })
    }

    /// Whether `version` will do.
    pub fn allows(&self, version: &Version) -> bool {
        match &self.caret {
            Some(req) => req.matches(version),
            None => *version >= self.least,
        }
    }

    /// In words, e.g. "1.4.0 or later", or for `^1.4.0`, "1.4.0 or later,
    /// before 2.0.0".
    pub fn words(&self) -> String {
        let least = &self.least;
        if self.caret.is_none() {
            return format!("{least} or later");
        }
        // The first number which is not 0 is the one a breaking change
        // moves.
        let below = match (least.major, least.minor) {
            (0, 0) => Version::new(0, 0, least.patch + 1),
            (0, minor) => Version::new(0, minor + 1, 0),
            (major, _) => Version::new(major + 1, 0, 0),
        };
        format!("{least} or later, before {below}")
    }
}

/// Whether `version` is older than `than`. Versions which are not semver
/// cannot be compared, so are not.
pub fn is_older(version: &str, than: &str) -> bool {
    match (Version::parse(version), Version::parse(than)) {
        (Ok(version), Ok(than)) => version < than,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

    use super::*;

    fn allows(least: &str, version: &str) -> bool {
        Least::parse(least)
            .unwrap()
            .allows(&Version::parse(version).unwrap())
    }

    #[test]
    fn a_plain_version_is_a_minimum() {
        assert!(allows("1.4.0", "1.4.0"));
        assert!(allows("1.4.0", "2.0.0"));
        assert!(allows("0.9.0", "0.10.0"));
        assert!(!allows("1.4.0", "1.3.9"));
        assert!(!allows("1.0.0", "1.0.0-beta"));
        assert_eq!(Least::parse("1.4.0").unwrap().words(), "1.4.0 or later");
    }

    #[test]
    fn a_caret_keeps_below_the_next_breaking_version() {
        assert!(allows("^1.4.0", "1.9.2"));
        assert!(!allows("^1.4.0", "2.0.0"));
        assert!(!allows("^1.4.0", "1.3.0"));
        assert!(allows("^0.2.3", "0.2.9"));
        assert!(!allows("^0.2.3", "0.3.0"));
        assert!(allows("^0.0.3", "0.0.3"));
        assert!(!allows("^0.0.3", "0.0.4"));
        let words = |least: &str| Least::parse(least).unwrap().words();
        assert_eq!(words("^1.4.0"), "1.4.0 or later, before 2.0.0");
        assert_eq!(words("^0.2.3"), "0.2.3 or later, before 0.3.0");
        assert_eq!(words("^0.0.3"), "0.0.3 or later, before 0.0.4");
    }

    #[test]
    fn only_a_whole_version_with_or_without_a_caret_is_read() {
        for text in ["1.4", "^1.4", "~1.4.0", ">=1.4.0", "*", "", "^", "one"] {
            assert_eq!(Least::parse(text), None, "{text:?}");
        }
    }
}
