//! How far a text put on the clipboard may go: the formats beside it that keep
//! it off the cloud clipboard and out of every clipboard history.

// -- Windows Imports --
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::core::{PCWSTR, w};

// -- Crate Imports --
use super::put_bytes;
use crate::platform::{Error, most_recent_error_code};

/// How far a text copied may go.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::platform) enum Reach {
    Everywhere,
    /// Not to the cloud clipboard.
    ThisPc,
    /// Nor into a clipboard history.
    Unkept,
}

impl Reach {
    /// Say so on the open clipboard.
    pub(in crate::platform) fn mark(self) -> Result<(), Error> {
        self.formats().iter().try_for_each(|format| put_no(*format))
    }

    /// The formats that say it.
    fn formats(self) -> &'static [PCWSTR] {
        match self {
            Reach::Everywhere => &[],
            Reach::ThisPc => &[CLOUD_UPLOAD],
            Reach::Unkept => &[CLOUD_UPLOAD, HISTORY_ALLOWED, MONITORS_EXCLUDED],
        }
    }
}

/// The formats that keep a copy off the cloud clipboard, out of the clipboard
/// history, and out of what any program watching the clipboard keeps, each a
/// DWORD of 0. The last counts by being there.
pub(in crate::platform) const CLOUD_UPLOAD: PCWSTR = w!("CanUploadToCloudClipboard");
pub(in crate::platform) const HISTORY_ALLOWED: PCWSTR = w!("CanIncludeInClipboardHistory");
pub(in crate::platform) const MONITORS_EXCLUDED: PCWSTR = w!("ExcludeClipboardContentFromMonitorProcessing");

/// On the open clipboard, ask Windows not to upload the content to the cloud
/// clipboard: the `CanUploadToCloudClipboard` format, a DWORD of 0. Local
/// clipboard history is not affected.
pub(in crate::platform) fn keep_local() -> Result<(), Error> {
    put_no(CLOUD_UPLOAD)
}

/// On the open clipboard, ask Windows to keep the content out of the
/// clipboard history (Win+V): the `CanIncludeInClipboardHistory` format, a
/// DWORD of 0.
pub(in crate::platform) fn keep_out_of_history() -> Result<(), Error> {
    put_no(HISTORY_ALLOWED)
}

/// Put a DWORD of 0 under the format `name` on the open clipboard.
fn put_no(name: PCWSTR) -> Result<(), Error> {
    // SAFETY: registers a format by a null-terminated name that outlives the
    // call.
    let format = unsafe { RegisterClipboardFormatW(name) };
    if format == 0 {
        return Err(Error::ClipboardFailed(most_recent_error_code()));
    }
    put_bytes(format, &0u32.to_le_bytes())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Reach;

    #[test]
    fn what_is_not_to_be_kept_says_so_to_the_cloud_to_windows_and_to_every_watcher() {
        let named = |reach: Reach| -> Vec<String> {
            // SAFETY: each is a null-terminated constant.
            reach.formats().iter().map(|name| unsafe { name.to_string() }.expect("a name")).collect()
        };
        assert!(named(Reach::Everywhere).is_empty());
        assert_eq!(named(Reach::ThisPc), ["CanUploadToCloudClipboard"]);
        assert_eq!(
            named(Reach::Unkept),
            ["CanUploadToCloudClipboard", "CanIncludeInClipboardHistory", "ExcludeClipboardContentFromMonitorProcessing"]
        );
    }
}
