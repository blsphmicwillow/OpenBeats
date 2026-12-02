//! Build numbers and update ordering.
//!
//! Every CI build is stamped with `OPENBEATS_BUILD` (the workflow run number),
//! and the update feed advertises `<semver>+build.<n>`. A fix shipped without a
//! version bump therefore still counts as newer: same core, higher build.
//! Semver itself ignores build metadata when comparing, so this module does
//! the ordering explicitly.

use semver::{BuildMetadata, Prerelease, Version};

/// The build number this binary was stamped with; 0 for local builds.
pub fn app_build() -> u64 {
    option_env!("OPENBEATS_BUILD")
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0)
}

/// Splits `1.1.1+build.57` into (`1.1.1`, 57). A missing or malformed build
/// number counts as 0.
pub fn split_build(version: &Version) -> (Version, u64) {
    let build = version
        .build
        .as_str()
        .strip_prefix("build.")
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let mut core = version.clone();
    core.pre = Prerelease::EMPTY;
    core.build = BuildMetadata::EMPTY;
    (core, build)
}

/// True when `remote` should replace the running build (`current` + `current_build`):
/// a greater semver core, or the same core with a greater build number.
/// Pre-release remotes and anything older are never newer, so a feed can
/// never downgrade anyone.
pub fn is_newer(current: &Version, current_build: u64, remote: &Version) -> bool {
    if !remote.pre.is_empty() {
        return false;
    }
    let (current_core, _) = split_build(current);
    let (remote_core, remote_build) = split_build(remote);
    match remote_core.cmp(&current_core) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => remote_build > current_build,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> semver::Version {
        semver::Version::parse(s).unwrap()
    }

    #[test]
    fn newer_core_wins() {
        assert!(is_newer(&v("1.1.1"), 57, &v("1.2.0+build.3")));
    }

    #[test]
    fn same_core_higher_build_wins() {
        assert!(is_newer(&v("1.1.1"), 57, &v("1.1.1+build.58")));
    }

    #[test]
    fn same_core_same_or_lower_build_loses() {
        assert!(!is_newer(&v("1.1.1"), 57, &v("1.1.1+build.57")));
        assert!(!is_newer(&v("1.1.1"), 57, &v("1.1.1+build.12")));
    }

    #[test]
    fn older_core_never_wins_even_with_huge_build() {
        assert!(!is_newer(&v("1.2.0"), 1, &v("1.1.9+build.9999")));
    }

    #[test]
    fn missing_or_malformed_build_counts_as_zero() {
        assert_eq!(split_build(&v("1.1.1+build.x")).1, 0);
        assert_eq!(split_build(&v("1.1.1")).1, 0);
        assert_eq!(split_build(&v("1.1.1+build.42")), (v("1.1.1"), 42));
        assert!(!is_newer(&v("1.1.1"), 5, &v("1.1.1")));
    }

    #[test]
    fn pre_release_remote_is_never_newer() {
        assert!(!is_newer(&v("1.1.1"), 5, &v("1.2.0-rc.1+build.9")));
    }

    #[test]
    fn app_build_defaults_to_zero_without_env() {
        if option_env!("OPENBEATS_BUILD").is_none() {
            assert_eq!(app_build(), 0);
        }
    }
}
