//! What Setup does over what is installed, from the two versions: nothing
//! installed is a fresh install, an older one an update, the same version a
//! repair, a newer one an older install that asks first. Versions compare
//! as three numbers; a suffix after `-` or `+` is left out, and a version
//! that does not read compares as the oldest.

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
pub(super) fn flow_over(carried: &str, installed: Option<&str>) -> (InstallerFlow, Option<VersionChange>) {
    let Some(installed) = installed else {
        return (InstallerFlow::Install, None);
    };
    match version_numbers(carried).cmp(&version_numbers(installed)) {
        Ordering::Greater => (InstallerFlow::Update, Some(VersionChange::Upgrade)),
        Ordering::Equal => (InstallerFlow::Repair, None),
        Ordering::Less => (InstallerFlow::Older, Some(VersionChange::Downgrade)),
    }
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
    use super::{dotted, flow_over, version_numbers};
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
        assert_eq!(flow_over("1.0.0", None), (InstallerFlow::Install, None));
        assert_eq!(flow_over("1.1.0", Some("1.0.0")), (InstallerFlow::Update, Some(VersionChange::Upgrade)));
        assert_eq!(flow_over("1.0.0", Some("1.0.0")), (InstallerFlow::Repair, None));
        assert_eq!(flow_over("1.0.0", Some("1.1.0")), (InstallerFlow::Older, Some(VersionChange::Downgrade)));
        assert_eq!(flow_over("1.0.0", Some("1.0.0+local")), (InstallerFlow::Repair, None));
    }
}
