//! Windows' own tray icons that Hexway shows its own of: Explorer registers
//! Volume, Network, Power, Location in use and Microphone in use with
//! whichever window holds the tray, and Hexway's quick settings and
//! indicators already show each, so with no record of the person's they are
//! off: on no bar and among no hidden icons. Only Explorer's own count; an
//! icon whose program cannot be read keeps the usual rule. Each is named by
//! its GUID, never by its tooltip, which carries levels and app names.

/// One of Windows' own icons Hexway shows its own of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WindowsIcon {
    Volume,
    Network,
    Battery,
    Location,
    Microphone,
}

impl WindowsIcon {
    /// Every one, in the order the Tray page lists them when absent.
    pub(crate) const ALL: [WindowsIcon; 5] =
        [WindowsIcon::Volume, WindowsIcon::Network, WindowsIcon::Battery, WindowsIcon::Location, WindowsIcon::Microphone];

    /// Its GUID, as the tray keeps one: the bytes an app's message carries,
    /// read little endian.
    pub(crate) fn guid(self) -> u128 {
        let first = match self {
            WindowsIcon::Volume => 0x7820_AE73,
            WindowsIcon::Network => 0x7820_AE74,
            WindowsIcon::Battery => 0x7820_AE75,
            WindowsIcon::Location => 0x7820_AE77,
            WindowsIcon::Microphone => 0x7820_AE82,
        };
        shell_guid(first)
    }

    /// Windows shows it only while an app uses what it stands for.
    pub(crate) fn shows_only_in_use(self) -> bool {
        matches!(self, WindowsIcon::Location | WindowsIcon::Microphone)
    }
}

/// The shell's tray GUID `{first-23E3-4229-82C1-E41CB67D5B9C}`.
fn shell_guid(first: u32) -> u128 {
    let mut bytes = [0u8; 16];
    bytes[..4].copy_from_slice(&first.to_le_bytes());
    bytes[4..6].copy_from_slice(&0x23E3u16.to_le_bytes());
    bytes[6..8].copy_from_slice(&0x4229u16.to_le_bytes());
    bytes[8..].copy_from_slice(&[0x82, 0xC1, 0xE4, 0x1C, 0xB6, 0x7D, 0x5B, 0x9C]);
    u128::from_le_bytes(bytes)
}

/// The Windows icon `guid` names, whoever registered it.
pub(crate) fn windows_icon(guid: u128) -> Option<WindowsIcon> {
    WindowsIcon::ALL.into_iter().find(|icon| icon.guid() == guid)
}

/// Whether the icon of `guid` added by `program` is one of Windows' own that
/// Hexway shows its own of: Explorer's, by its file name. An unread program
/// keeps the usual rule.
pub(crate) fn duplicates_hexway(guid: u128, program: Option<&str>) -> bool {
    let Some(program) = program else {
        return false;
    };
    let file = program.rsplit(['\\', '/']).next().unwrap_or(program);
    windows_icon(guid).is_some() && file.trim().eq_ignore_ascii_case("explorer.exe")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{WindowsIcon, duplicates_hexway, windows_icon};
    use crate::config::parse_guid;

    const EXPLORER: Option<&str> = Some("C:\\Windows\\explorer.exe");

    #[test]
    fn the_five_guids_read_as_written() {
        let written = [
            (WindowsIcon::Volume, "{7820AE73-23E3-4229-82C1-E41CB67D5B9C}"),
            (WindowsIcon::Network, "{7820AE74-23E3-4229-82C1-E41CB67D5B9C}"),
            (WindowsIcon::Battery, "{7820AE75-23E3-4229-82C1-E41CB67D5B9C}"),
            (WindowsIcon::Location, "{7820AE77-23E3-4229-82C1-E41CB67D5B9C}"),
            (WindowsIcon::Microphone, "{7820AE82-23E3-4229-82C1-E41CB67D5B9C}"),
        ];
        for (icon, text) in written {
            let guid = parse_guid(text).expect("a guid");
            assert_eq!(icon.guid(), guid, "{text}");
            assert_eq!(windows_icon(guid), Some(icon), "{text}");
        }
    }

    #[test]
    fn only_explorer_s_own_five_are_off_and_an_unread_owner_keeps_the_usual_rule() {
        for icon in WindowsIcon::ALL {
            assert!(duplicates_hexway(icon.guid(), EXPLORER), "{icon:?}");
            assert!(duplicates_hexway(icon.guid(), Some("c:/windows/EXPLORER.EXE")), "{icon:?}: any case, either slash");
            assert!(!duplicates_hexway(icon.guid(), Some("C:\\Apps\\explorer.exe.bak")), "{icon:?}: another program");
            assert!(!duplicates_hexway(icon.guid(), Some("C:\\Apps\\Spoof.exe")), "{icon:?}: another program");
            assert!(!duplicates_hexway(icon.guid(), None), "{icon:?}: fails open");
        }
        for kept in ["{7820AE78-23E3-4229-82C1-E41CB67D5B9C}", "{7820AE81-23E3-4229-82C1-E41CB67D5B9C}"] {
            let guid = parse_guid(kept).expect("a guid");
            assert!(!duplicates_hexway(guid, EXPLORER), "{kept}: Safely Remove and Windows Update stay");
            assert_eq!(windows_icon(guid), None);
        }
        assert!(!duplicates_hexway(0x1234, EXPLORER), "an unknown GUID");
    }

    #[test]
    fn location_and_microphone_show_only_while_in_use() {
        let in_use: Vec<WindowsIcon> = WindowsIcon::ALL.into_iter().filter(|icon| icon.shows_only_in_use()).collect();
        assert_eq!(in_use, [WindowsIcon::Location, WindowsIcon::Microphone]);
    }
}
