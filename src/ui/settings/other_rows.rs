//! The rows of the Start, Commands and routines, Hives, Keyboard, Setup and
//! About pages; the editors' rows come from the model (`editor`).

// -- Crate Imports --
use super::copy;
use super::pages::Page;
use super::rows::{Control, ON_OFF, RowId, RowSpec, row};
use crate::config::SettingKey;

const RESET: Control = Control::Confirm(copy::RESET_BUTTON);
const HANDOVER: Control = Control::Confirm(copy::HANDOVER_BUTTON);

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
        RowId::AccountName,
        copy::ACCOUNT_NAME,
        Some(SettingKey::AccountAlias),
        Control::TextField,
    ),
    row(
        RowId::AccountPicture,
        copy::ACCOUNT_PICTURE,
        Some(SettingKey::AccountPicture),
        Control::Button(copy::ACCOUNT_PICTURE_BUTTON),
    ),
    row(
        RowId::LockLayout,
        copy::LOCK_LAYOUT,
        Some(SettingKey::StartLockLayout),
        ON_OFF,
    ),
    row(
        RowId::PanelSide,
        copy::PANEL_SIDE,
        Some(SettingKey::StartSide),
        Control::Segmented(copy::PANEL_SIDE_CHOICES),
    ),
    row(
        RowId::Band,
        copy::BAND,
        Some(SettingKey::StartSideItems),
        Control::BandList,
    ),
    row(
        RowId::TerminalOpens,
        copy::TERMINAL_OPENS,
        Some(SettingKey::StartTerminal),
        Control::Shells,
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

pub(super) const GET_STARTED: &[RowSpec] = &[
    row(RowId::Welcome, copy::WELCOME, None, Control::Note),
    row(
        RowId::Preset,
        copy::PRESET,
        Some(SettingKey::Preset),
        Control::Segmented(copy::PRESET_CHOICES),
    ),
    row(
        RowId::StartEmpty,
        copy::START_EMPTY,
        None,
        Control::Button(copy::START_EMPTY_BUTTON),
    ),
    row(
        RowId::OpenStart,
        copy::OPEN_START,
        None,
        Control::Button(copy::OPEN_START_BUTTON),
    ),
    row(RowId::Handover, copy::HANDOVER, None, HANDOVER),
    row(
        RowId::StartHotkey,
        copy::START_HOTKEY,
        Some(SettingKey::StartHotkey),
        Control::Hotkey,
    ),
    row(RowId::OpenScreens, copy::OPEN_SCREENS, None, Control::Door(Page::Screens)),
    row(
        RowId::Alignment,
        copy::GET_STARTED_ALIGNMENT,
        Some(SettingKey::WindowAlignment),
        Control::Segmented(copy::ALIGNMENT_CHOICES),
    ),
    row(RowId::StartWithWindows, copy::START_WITH_WINDOWS, None, ON_OFF),
    row(RowId::WayBack, copy::WAY_BACK, None, Control::Note),
    row(RowId::TaskbarPage, copy::TASKBAR_LATER, None, Control::Door(Page::Taskbar)),
    row(
        RowId::FinishGetStarted,
        copy::FINISH_GET_STARTED,
        None,
        Control::Button(copy::FINISH_BUTTON),
    ),
];

pub(super) const COMMANDS: &[RowSpec] = &[
    row(
        RowId::NewRoutine,
        copy::NEW_ROUTINE,
        None,
        Control::Button(copy::NEW_ROUTINE_BUTTON),
    ),
    row(
        RowId::NewCommand,
        copy::NEW_COMMAND,
        None,
        Control::Button(copy::NEW_COMMAND_BUTTON),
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
    row(RowId::QuietHotkey, copy::KEYBOARD_QUIET_HOTKEY, Some(SettingKey::QuietHotkey), Control::Hotkey),
    row(RowId::TrayHotkey, copy::TRAY_HOTKEY, Some(SettingKey::TrayHotkey), Control::Hotkey),
    row(RowId::HistoryHotkey, copy::HISTORY_HOTKEY, Some(SettingKey::HistoryHotkey), Control::Hotkey),
    row(RowId::WinKeyStart, copy::WIN_KEY_START, None, ON_OFF),
    row(RowId::WinKeyShortcuts, copy::WIN_KEY_SHORTCUTS, None, ON_OFF),
    row(RowId::LeaveWinKeyTo, copy::LEAVE_WIN_KEY_TO, Some(SettingKey::LeaveWinKeyTo), Control::TextField),
    row(RowId::HiveHotkeysEmpty, copy::HIVE_HOTKEYS, None, Control::Note),
    row(RowId::ShortcutList, copy::SHORTCUT_LIST, None, Control::Note),
];

pub(super) const SETUP: &[RowSpec] = &[
    row(RowId::Handover, copy::HANDOVER, None, HANDOVER),
    row(
        RowId::ConfigFile,
        copy::CONFIG_FILE,
        None,
        Control::Button(copy::CONFIG_FILE_BUTTON),
    ),
    row(RowId::Locks, copy::LOCKS, None, Control::Lines),
    row(
        RowId::ExportSetup,
        copy::EXPORT_SETUP,
        None,
        Control::Button(copy::EXPORT_BUTTON),
    ),
    row(RowId::ExportParts, copy::EXPORT_PARTS, None, Control::Lines),
    row(RowId::ExportLines, copy::EXPORT_LINES, None, Control::Lines),
    row(
        RowId::ExportSave,
        copy::EXPORT_SAVE,
        None,
        Control::Button(copy::EXPORT_SAVE_BUTTON),
    ),
    row(
        RowId::ExportCancel,
        copy::EXPORT_CANCEL,
        None,
        Control::Button(copy::SETUP_CANCEL_BUTTON),
    ),
    row(
        RowId::ImportSetup,
        copy::IMPORT_SETUP,
        None,
        Control::Button(copy::IMPORT_BUTTON),
    ),
    row(RowId::ImportLines, copy::IMPORT_LINES, None, Control::Lines),
    row(
        RowId::ImportMode,
        copy::IMPORT_MODE,
        None,
        Control::Segmented(&copy::IMPORT_MODES),
    ),
    row(
        RowId::ImportConfirm,
        copy::IMPORT_CONFIRM,
        None,
        Control::Confirm(copy::IMPORT_CONFIRM_BUTTON),
    ),
    row(
        RowId::ImportCancel,
        copy::IMPORT_CANCEL,
        None,
        Control::Button(copy::SETUP_CANCEL_BUTTON),
    ),
    row(
        RowId::Backups,
        copy::BACKUPS,
        None,
        Control::Button(copy::BACKUPS_BUTTON),
    ),
    row(
        RowId::RemoveUnusedPictures,
        copy::REMOVE_UNUSED_PICTURES,
        None,
        Control::Button(copy::REMOVE_UNUSED_BUTTON),
    ),
    row(
        RowId::RestorePictures,
        copy::RESTORE_PICTURES,
        None,
        Control::Button(copy::RESTORE_PICTURES_BUTTON),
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
    row(RowId::StartWithWindows, copy::START_WITH_WINDOWS, None, ON_OFF),
    row(
        RowId::ShowGetStarted,
        copy::SHOW_GET_STARTED,
        None,
        Control::Button(copy::SHOW_GET_STARTED_BUTTON),
    ),
    row(
        RowId::Quit,
        copy::QUIT,
        None,
        Control::Confirm(copy::QUIT_BUTTON),
    ),
    row(RowId::Version, copy::VERSION, None, Control::Value),
    row(RowId::Uninstall, copy::UNINSTALL, None, Control::Button(copy::UNINSTALL_BUTTON)),
];
