//! The account's words in Start: its menu's rows, the reasons a row is off,
//! the name field's placeholder, the line under the name in the two-line
//! head, the picker's title and Letters' note, and the power menu's Sleep and
//! Hibernate. None of them ever names a name.

// -- Crate Imports --
use super::OffReason;
use crate::locale::TextKey;

pub(in crate::ui::start) const CHANGE_NAME: TextKey = TextKey::new("start.account.change_name");
pub(in crate::ui::start) const USE_WINDOWS_NAME: TextKey = TextKey::new("start.account.use_windows_name");
pub(in crate::ui::start) const CHANGE_PICTURE: TextKey = TextKey::new("start.account.change_picture");
pub(in crate::ui::start) const USE_WINDOWS_PICTURE: TextKey = TextKey::new("start.account.use_windows_picture");
pub(in crate::ui::start) const ACCOUNT_SETTINGS: TextKey = TextKey::new("start.account.windows_settings");
pub(in crate::ui::start) const SWITCH_USER: TextKey = TextKey::new("action.switch_user");
pub(in crate::ui::start) const LOCK: TextKey = TextKey::new("action.lock");
pub(in crate::ui::start) const SIGN_OUT: TextKey = TextKey::new("action.sign_out");
pub(in crate::ui::start) const SIGN_OUT_QUESTION: TextKey = TextKey::new("action.sign_out_question");
pub(in crate::ui::start) const PICTURE_MISSING: TextKey = TextKey::new("start.account.picture_missing");
pub(in crate::ui::start) const NAME_PLACEHOLDER: TextKey = TextKey::new("start.account.name_placeholder");
pub(in crate::ui::start) const WINDOWS_ACCOUNT: TextKey = TextKey::new("start.account.windows_account");
pub(in crate::ui::start) const PICKER_TITLE: TextKey = TextKey::new("start.account.picker_title");
pub(in crate::ui::start) const LETTERS_NEED_NAME: TextKey = TextKey::new("start.account.letters_need_name");
pub(in crate::ui::start) const PICTURE_CHANGED: TextKey = TextKey::new("start.said.picture_changed");
pub(in crate::ui::start) const BACK_TO_PICTURE: TextKey = TextKey::new("start.said.back_to_picture");
pub(in crate::ui::start) const SLEEP: TextKey = TextKey::new("action.sleep");
pub(in crate::ui::start) const HIBERNATE: TextKey = TextKey::new("action.hibernate");

impl OffReason {
    /// The line under a row that is off for this reason, wherever it shows.
    pub fn note(self) -> TextKey {
        off_note(self)
    }
}

/// The line under a row that is off.
pub(in crate::ui::start) fn off_note(reason: OffReason) -> TextKey {
    match reason {
        OffReason::TurnedOff => TextKey::new("start.account.turned_off"),
        OffReason::RemoteSession => TextKey::new("start.account.remote_session"),
        OffReason::CannotSleep => TextKey::new("start.account.cannot_sleep"),
        OffReason::PowerButtonSleeps => TextKey::new("start.account.power_button_sleeps"),
    }
}
