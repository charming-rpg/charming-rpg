//! What this build of Charming is, and which version of the API it serves
//! (see Versions in docs/server/versions.md).

use serde::{Deserialize, Serialize};

/// The API's own version, in semver. Its major version is the one in the
/// path, `/api/v1`. A minor version adds to the API without breaking
/// clients; a major version may break them, and gets a new path.
pub const API_VERSION: &str = "1.358.0";

/// Charming's version, from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The git commit Charming was built from, or `unknown` (see build.rs).
pub const COMMIT: &str = env!("CHARMING_COMMIT");

/// Whether the build's sources differed from `COMMIT` (see build.rs).
pub const DIRTY: bool = !env!("CHARMING_DIRTY").is_empty();

/// What the browser's modules say they were built from, if that is not this
/// server's sources: their commit, or `unstamped`. Empty if they match, or
/// there are none (see build.rs).
const MODULES: &str = env!("CHARMING_MODULES");

/// A line for a developer when the modules embedded were built from other
/// sources than this server, or none, as `charming-rpg version` and a starting
/// server say it.
#[must_use]
pub fn modules_note() -> Option<String> {
    modules_said(MODULES, COMMIT)
}

fn modules_said(modules: &str, commit: &str) -> Option<String> {
    let short = |c: &str| c.chars().take(SHORT_COMMIT).collect::<String>();
    match modules {
        "" => None,
        "unstamped" => Some(
            "the browser modules carry no stamp, so they may not be built from these sources: run scripts/build-module.sh".into(),
        ),
        built => Some(format!(
            "the browser modules were built from other sources than this server's (they say commit {}, this server is commit {}): run scripts/build-module.sh",
            short(built),
            short(commit)
        )),
    }
}

/// How much of a commit is shown to people; `unknown` also fits.
const SHORT_COMMIT: usize = 7;

/// What `GET /api/v1/version` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionInfo {
    /// The API's version, e.g. `1.0.0`.
    pub api: String,
    /// Charming's version, e.g. `0.1.0`.
    pub version: String,
    /// The git commit it was built from.
    pub commit: String,
    /// Whether it was built with changes not yet committed. A server before
    /// API 1.2.0 does not say.
    #[serde(default)]
    pub dirty: bool,
}

impl VersionInfo {
    /// This build's versions.
    pub fn this() -> Self {
        VersionInfo {
            api: API_VERSION.into(),
            version: VERSION.into(),
            commit: COMMIT.into(),
            dirty: DIRTY,
        }
    }

    /// The API's major version, e.g. 1 for `1.0.0`.
    pub fn api_major(&self) -> Option<u64> {
        self.api.split('.').next()?.parse().ok()
    }

    /// e.g. `charming-rpg 0.1.0 (commit ae48d41, dirty), API 1.0.0`
    pub fn text(&self) -> String {
        let commit: String = self.commit.chars().take(SHORT_COMMIT).collect();
        let dirty = if self.dirty { ", dirty" } else { "" };
        format!(
            "charming-rpg {} (commit {commit}{dirty}), API {}",
            self.version, self.api
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_api_major_version_is_the_first_number() {
        let info = |api: &str| VersionInfo {
            api: api.into(),
            version: VERSION.into(),
            commit: COMMIT.into(),
            dirty: false,
        };
        assert_eq!(info("1.0.0").api_major(), Some(1));
        assert_eq!(info("12.3.4").api_major(), Some(12));
        assert_eq!(info("soon").api_major(), None);
        assert_eq!(VersionInfo::this().api_major(), Some(1));
    }

    #[test]
    fn the_text_gives_a_short_commit_and_says_if_it_is_dirty() {
        let mut info = VersionInfo {
            api: "1.2.0".into(),
            version: "0.1.0".into(),
            commit: "e1b40734ad072e9cabca72408c991158d12b59fa".into(),
            dirty: false,
        };
        assert_eq!(
            info.text(),
            "charming-rpg 0.1.0 (commit e1b4073), API 1.2.0"
        );
        info.dirty = true;
        assert_eq!(
            info.text(),
            "charming-rpg 0.1.0 (commit e1b4073, dirty), API 1.2.0"
        );
        info.commit = "unknown".into();
        info.dirty = false;
        assert_eq!(
            info.text(),
            "charming-rpg 0.1.0 (commit unknown), API 1.2.0"
        );
    }

    #[test]
    fn modules_of_other_sources_are_said() {
        assert_eq!(modules_said("", "abcdef0123"), None);
        let said = modules_said("1234567890", "abcdef0123").unwrap();
        assert!(said.contains("other sources than this server's (they say commit 1234567, this server is commit abcdef0)"));
        assert!(
            modules_said("unstamped", "abc")
                .unwrap()
                .contains("no stamp")
        );
    }

    #[test]
    fn a_server_before_api_1_2_says_nothing_of_dirty() {
        let info: VersionInfo =
            serde_json::from_str(r#"{"api": "1.1.0", "version": "0.1.0", "commit": "abc"}"#)
                .unwrap();
        assert!(!info.dirty);
    }

    #[test]
    fn this_build_found_its_commit_in_a_git_checkout() {
        // Fails if `unknown` was left behind by an earlier build, as long as
        // git works where the tests run.
        let git = std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .output();
        if git.is_ok_and(|o| o.status.success()) {
            assert_ne!(COMMIT, "unknown");
        }
    }
}
