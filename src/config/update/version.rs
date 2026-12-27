//! A release's version: three plain numbers, compared as numbers. It names a
//! file and an address, so nothing else is read as one.

// -- Std Imports --
use std::fmt;

/// `major.minor.patch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct UpdateVersion([u32; 3]);

impl UpdateVersion {
    /// The name of its Setup, as a release carries it.
    pub fn setup_file(self) -> String {
        format!("Hexway-Setup-{self}.exe")
    }

    /// `text` as three numbers of digits alone, none with a leading zero, so
    /// the version writes back as it was read.
    pub fn parse(text: &str) -> Option<UpdateVersion> {
        let mut parts = text.split('.').map(|part| {
            let plain = part.bytes().all(|byte| byte.is_ascii_digit()) && (part == "0" || !part.starts_with('0'));
            if plain { part.parse::<u32>().ok() } else { None }
        });
        let numbers = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(UpdateVersion(numbers))
    }
}

impl fmt::Display for UpdateVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(formatter, "{major}.{minor}.{patch}")
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::UpdateVersion;

    #[test]
    fn three_plain_numbers_read_and_compare_as_numbers() {
        let version = |text| UpdateVersion::parse(text).unwrap();
        assert_eq!(version("1.10.0").to_string(), "1.10.0");
        assert!(version("1.10.0") > version("1.9.9"));
        for bad in ["", "1", "1.4", "1.4.0.1", "1.4.0-beta", "v1.4.0", " 1.4.0", "1.+4.0", "1.04.0", "1..0", "1.4.99999999999"] {
            assert_eq!(UpdateVersion::parse(bad), None, "{bad:?}");
        }
        assert!(UpdateVersion::parse(env!("CARGO_PKG_VERSION")).is_some());
    }
}
