//! The rows of the Start page.

// -- Crate Imports --
use super::copy;
use super::other_rows::RESET;
use super::pages::Page;
use super::rows::{Control, ON_OFF, RowId, RowSpec, row};
use crate::config::SettingKey;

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
        RowId::AccountLayout,
        copy::ACCOUNT_LAYOUT,
        Some(SettingKey::AccountLayout),
        Control::AccountLayouts,
    ),
    row(
        RowId::NotchSize,
        copy::NOTCH_SIZE,
        Some(SettingKey::AccountNotchSize),
        Control::Segmented(copy::NOTCH_SIZE_CHOICES),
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
