//! Where a newer Hexway is looked for: the releases of the source code's page
//! (`source_address`). While there is no such page nothing goes online, and
//! nothing says a word about updates.
//!
//! `HEXWAY_REHEARSAL_SOURCE`, set while building, puts a test server in its
//! place. A build without debug assertions, as every release is, stops when it
//! is set.

// -- Crate Imports --
use crate::config::{UpdateVersion, source_address};

const PRACTICE: Option<&str> = option_env!("HEXWAY_REHEARSAL_SOURCE");

const PRACTISES: bool = match PRACTICE {
    Some(address) => !address.is_empty(),
    None => false,
};

const _: () = assert!(cfg!(debug_assertions) || !PRACTISES, "HEXWAY_REHEARSAL_SOURCE is set: a release looks at Hexway's own page");

/// The page the releases hang under, when there is one.
pub(in crate::app) fn update_source() -> Option<&'static str> {
    if PRACTISES { PRACTICE } else { source_address() }.map(|page| page.trim_end_matches('/'))
}

/// The page of the newest release, for the person.
pub(in crate::app) fn download_page(source: &str) -> String {
    format!("{source}/releases/latest")
}

/// The signed words of the newest release.
pub(super) fn feed_address(source: &str) -> String {
    format!("{source}/releases/latest/download/update.txt")
}

/// The Setup of `version`, named by its own release: a release published
/// meanwhile does not change what is fetched.
pub(super) fn setup_address(source: &str, version: UpdateVersion) -> String {
    format!("{source}/releases/download/v{version}/{}", version.setup_file())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PRACTISES, download_page, feed_address, setup_address, update_source};
    use crate::config::{UpdateVersion, source_address};

    #[test]
    fn the_releases_hang_under_the_source_code_s_page_and_no_other() {
        if !PRACTISES {
            assert_eq!(update_source(), source_address(), "none named: nothing is asked anywhere");
        }
    }

    #[test]
    fn the_words_come_from_the_latest_release_and_setup_from_its_own() {
        let source = "https://example.org/a/hexway";
        let version = UpdateVersion::parse("1.4.1").unwrap();
        assert_eq!(download_page(source), "https://example.org/a/hexway/releases/latest");
        assert_eq!(feed_address(source), "https://example.org/a/hexway/releases/latest/download/update.txt");
        let setup = "https://example.org/a/hexway/releases/download/v1.4.1/Hexway-Setup-1.4.1.exe";
        assert_eq!(setup_address(source, version), setup);
    }
}
