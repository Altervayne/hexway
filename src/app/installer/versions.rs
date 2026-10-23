//! What Setup does over what is installed, from the two versions: nothing
//! installed is a fresh install, an older one an update, the same version a
//! repair, or an update when it is another build of it, a newer one an older
//! install that asks first. Versions compare as three numbers; a suffix
//! after `-` or `+` is left out, and a version that does not read compares
//! as the oldest.

// -- Std Imports --
use std::cmp::Ordering;

// -- Crate Imports --
use crate::config::VersionChange;
use crate::ui::InstallerFlow;

/// `version`'s three numbers.
pub(super) fn version_numbers(version: &str) -> [u32; 3] {
    let core = version.trim().split(['-', '+']).next().unwrap_or_default();
    let mut numbers = [0; 3];
    for (slot, part) in numbers.iter_mut().zip(core.split('.')) {
        *slot = part.trim().parse().unwrap_or(0);
    }
    numbers
}

/// The flow Setup carrying `carried` takes over `installed`, and the
/// direction of the version change its save point is named for.
/// `other_build` says the installed program is another build than the one
/// carried: the same version then updates, with its save point.
pub(super) fn flow_over(
    carried: &str,
    installed: Option<&str>,
    other_build: bool,
) -> (InstallerFlow, Option<VersionChange>) {
    let Some(installed) = installed else {
        return (InstallerFlow::Install, None);
    };
    match version_numbers(carried).cmp(&version_numbers(installed)) {
        Ordering::Greater => (InstallerFlow::Update, Some(VersionChange::Upgrade)),
        Ordering::Equal if other_build => (InstallerFlow::Update, Some(VersionChange::Upgrade)),
        Ordering::Equal => (InstallerFlow::Repair, None),
        Ordering::Less => (InstallerFlow::Older, Some(VersionChange::Downgrade)),
    }
}

/// Whether the build `recorded` in the install record, a SHA-256, is another
/// than the one `carried`: only when both are known.
pub(super) fn is_other_build(recorded: Option<&str>, carried: &str) -> bool {
    let known = |hash: &str| !hash.trim().is_empty();
    recorded.is_some_and(|recorded| known(recorded) && known(carried) && !recorded.trim().eq_ignore_ascii_case(carried.trim()))
}

/// A version read from a program's resource, as the pages write it.
pub(super) fn dotted([major, minor, patch, _]: [u16; 4]) -> String {
    format!("{major}.{minor}.{patch}")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{dotted, flow_over, is_other_build, version_numbers};
    use crate::config::VersionChange;
    use crate::ui::InstallerFlow;

    #[test]
    fn versions_compare_as_numbers_and_a_suffix_is_left_out() {
        assert_eq!(version_numbers("1.10.2"), [1, 10, 2]);
        assert_eq!(version_numbers("2.0.0-beta.1"), [2, 0, 0]);
        assert_eq!(version_numbers("1"), [1, 0, 0]);
        assert_eq!(version_numbers("junk"), [0, 0, 0]);
        assert!(version_numbers("1.10.0") > version_numbers("1.9.9"));
        assert_eq!(dotted([1, 2, 3, 0]), "1.2.3");
    }

    #[test]
    fn the_flow_follows_what_is_installed() {
        assert_eq!(flow_over("1.0.0", None, false), (InstallerFlow::Install, None));
        assert_eq!(flow_over("1.1.0", Some("1.0.0"), false), (InstallerFlow::Update, Some(VersionChange::Upgrade)));
        assert_eq!(flow_over("1.0.0", Some("1.0.0"), false), (InstallerFlow::Repair, None));
        assert_eq!(flow_over("1.0.0", Some("1.1.0"), false), (InstallerFlow::Older, Some(VersionChange::Downgrade)));
        assert_eq!(flow_over("1.0.0", Some("1.0.0+local"), false), (InstallerFlow::Repair, None));
    }

    #[test]
    fn the_same_version_from_another_build_updates_with_its_save_point_and_the_same_build_repairs() {
        let (installed, carried) = ("a".repeat(64), "b".repeat(64));
        let other = is_other_build(Some(&installed), &carried);
        assert!(other);
        assert_eq!(flow_over("1.0.0", Some("1.0.0"), other), (InstallerFlow::Update, Some(VersionChange::Upgrade)));
        let same = is_other_build(Some(&installed.to_uppercase()), &installed);
        assert!(!same, "the same hash in either case");
        assert_eq!(flow_over("1.0.0", Some("1.0.0"), same), (InstallerFlow::Repair, None));
        assert!(!is_other_build(None, &carried), "no record: never claimed different");
        assert!(!is_other_build(Some(""), &carried), "a record without a hash");
        assert!(!is_other_build(Some(&installed), ""), "nothing carried to compare");
        assert_eq!(flow_over("1.1.0", Some("1.0.0"), true).0, InstallerFlow::Update);
        assert_eq!(flow_over("1.0.0", Some("1.1.0"), true).0, InstallerFlow::Older, "an older build stays older");
    }
}
