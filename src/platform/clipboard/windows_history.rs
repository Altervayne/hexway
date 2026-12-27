//! Whether Windows keeps a clipboard history of its own. Never written.

// -- Crate Imports --
use crate::platform::registry_read::{Hive, dword};

const CLIPBOARD_KEY: &str = r"Software\Microsoft\Clipboard";
const HISTORY_VALUE: &str = "EnableClipboardHistory";

/// Whether the person's clipboard history is on in Windows. It is off until
/// turned on.
pub fn windows_history_is_on() -> bool {
    dword(Hive::User, CLIPBOARD_KEY, HISTORY_VALUE).is_some_and(|value| value != 0)
}
