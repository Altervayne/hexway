//! Windows' record of which apps use the microphone, the camera and the
//! location: the consent store under the current user's registry, read and
//! watched, never written. Each capability's key holds one entry per app
//! (packaged apps by their family name, other programs under `NonPackaged`
//! by their path), each with the last time a use started and stopped. The
//! reading is raw; deciding what is in use is the application's. The store
//! also holds the privacy switches that keep apps from a capability.

// Submodules.
mod consent_store;
mod consent_watch;
mod registry_watch;

pub use consent_store::{consent_denied, read_consent};
pub(in crate::platform) use consent_store::{OpenKey, subkey_name};
pub use consent_watch::ConsentWatch;

/// A capability whose use the consent store records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsentCapability {
    Microphone,
    Camera,
    Location,
}

impl ConsentCapability {
    pub const ALL: [ConsentCapability; 3] =
        [ConsentCapability::Microphone, ConsentCapability::Camera, ConsentCapability::Location];

    /// Its key under the consent store.
    fn key_name(self) -> &'static str {
        match self {
            ConsentCapability::Microphone => "microphone",
            ConsentCapability::Camera => "webcam",
            ConsentCapability::Location => "location",
        }
    }

    pub fn index(self) -> usize {
        match self {
            ConsentCapability::Microphone => 0,
            ConsentCapability::Camera => 1,
            ConsentCapability::Location => 2,
        }
    }
}

/// One app's entry: its key name as Windows wrote it (a package family name
/// or a program path with `#` for `\`), and the last start and stop of its
/// use as `FILETIME` values, zero when unset. The name is another app's
/// text: shown only when the person asks, never written anywhere.
#[derive(Clone, PartialEq, Eq)]
pub struct ConsentEntry {
    pub name: String,
    pub last_start: u64,
    pub last_stop: u64,
}

impl std::fmt::Debug for ConsentEntry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "ConsentEntry({} characters, start {}, stop {})",
            self.name.chars().count(),
            self.last_start,
            self.last_stop
        )
    }
}

/// The consent store's key, under the current user.
const CONSENT_STORE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\";

/// The key path of `capability`.
fn capability_key(capability: ConsentCapability) -> String {
    format!("{CONSENT_STORE}{}", capability.key_name())
}

/// The key path of `capability`, NUL-terminated.
fn capability_path(capability: ConsentCapability) -> Vec<u16> {
    capability_key(capability).encode_utf16().chain(std::iter::once(0)).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ConsentCapability, ConsentEntry, capability_path};

    #[test]
    fn each_capability_has_its_own_key_and_index() {
        let path = String::from_utf16_lossy(&capability_path(ConsentCapability::Camera));
        assert!(path.ends_with("ConsentStore\\webcam\0"), "{path}");
        for (index, capability) in ConsentCapability::ALL.into_iter().enumerate() {
            assert_eq!(capability.index(), index);
        }
    }

    #[test]
    fn an_entry_prints_no_name() {
        let entry = ConsentEntry { name: "C:#Secret#app.exe".to_owned(), last_start: 1, last_stop: 0 };
        let printed = format!("{entry:?}");
        assert!(!printed.contains("Secret"), "{printed}");
    }
}
