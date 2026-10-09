//! The rows of the Start, Hives, Keyboard, Setup and About pages.

// -- Crate Imports --
use super::copy;
use super::pages::Page;
use super::rows::{Control, ON_OFF, RowId, RowSpec, row};
use crate::config::SettingKey;

const RESET: Control = Control::Confirm(copy::RESET_BUTTON);

pub(super) const START: &[RowSpec] = &[
    row(
        RowId::OpenStart,
        copy::OPEN_START,
        None,
        Control::Button(copy::OPEN_START_BUTTON),
    ),
    row(
        RowId::EditLayout,
        copy::EDIT_LAYOUT,
        None,
        Control::Button(copy::EDIT_LAYOUT_BUTTON),
    ),
    row(
        RowId::LockLayout,
        copy::LOCK_LAYOUT,
        Some(SettingKey::StartLockLayout),
        ON_OFF,
    ),
    row(
        RowId::Band,
        copy::BAND,
        Some(SettingKey::StartBand),
        Control::BandList,
    ),
    row(
        RowId::StartHotkey,
        copy::START_HOTKEY,
        Some(SettingKey::StartHotkey),
        Control::Hotkey,
    ),
    row(
        RowId::ResetPage(Page::Start),
        copy::RESET_START,
        None,
        RESET,
    ),
];

pub(super) const HIVES: &[RowSpec] = &[
    row(
        RowId::HiveMode,
        copy::HIVE_MODE,
        Some(SettingKey::HiveDefaultMode),
        Control::Segmented(copy::HIVE_MODE_CHOICES),
    ),
    row(
        RowId::Outlines,
        copy::OUTLINES,
        Some(SettingKey::HiveOutlines),
        ON_OFF,
    ),
    row(
        RowId::MemberTabs,
        copy::MEMBER_TABS,
        Some(SettingKey::HiveMemberTabs),
        ON_OFF,
    ),
    row(
        RowId::PutBackHotkey,
        copy::PUT_BACK_HOTKEY,
        Some(SettingKey::HivePutBackHotkey),
        Control::Hotkey,
    ),
    row(
        RowId::ResetPage(Page::Hives),
        copy::RESET_HIVES,
        None,
        RESET,
    ),
];

pub(super) const KEYBOARD: &[RowSpec] = &[
    row(
        RowId::StartHotkey,
        copy::KEYBOARD_START_HOTKEY,
        Some(SettingKey::StartHotkey),
        Control::Hotkey,
    ),
    row(
        RowId::PutBackHotkey,
        copy::KEYBOARD_PUT_BACK_HOTKEY,
        Some(SettingKey::HivePutBackHotkey),
        Control::Hotkey,
    ),
];

pub(super) const SETUP: &[RowSpec] = &[
    row(
        RowId::ConfigFile,
        copy::CONFIG_FILE,
        None,
        Control::Button(copy::CONFIG_FILE_BUTTON),
    ),
    row(RowId::Locks, copy::LOCKS, None, Control::Lines),
    row(
        RowId::Backups,
        copy::BACKUPS,
        None,
        Control::Button(copy::BACKUPS_BUTTON),
    ),
    row(RowId::ResetAll, copy::RESET_ALL, None, RESET),
];

pub(super) const ABOUT: &[RowSpec] = &[
    row(
        RowId::Language,
        copy::LANGUAGE,
        Some(SettingKey::Language),
        Control::Languages,
    ),
    row(RowId::Folders, copy::FOLDERS, None, Control::Lines),
    row(
        RowId::WindowsTaskbar,
        copy::WINDOWS_TASKBAR,
        None,
        Control::Button(copy::WINDOWS_TASKBAR_BUTTON),
    ),
    row(
        RowId::Quit,
        copy::QUIT,
        None,
        Control::Confirm(copy::QUIT_BUTTON),
    ),
];
