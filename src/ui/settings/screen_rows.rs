//! The rows of the Screens page: the map, the selected screen's own rows
//! (its bar on or off, its edge, size, form, content, the modules of a custom
//! bar, which windows it lists, how it pops out), the rows for every screen
//! (the edge everywhere, new screens, where Start's hotkey opens Start, and
//! what fullscreen does), and the screens not connected. Which rows show
//! follows the selected screen: a top or bottom bar offers a thickness, a
//! left or right one a width, only a custom bar its module switches, and
//! only a popped-out islands bar its islands' rows.

// -- Crate Imports --
use super::copy;
use super::model::SettingsModel;
use super::rows::{Control, RowId, RowSpec, row};
use crate::config::{BarForm, BarKey, BarModule, BarProfile, BarVisibility, SettingKey};

const fn module(id: BarModule, words: copy::RowCopy) -> RowSpec {
    row(RowId::ScreenModule(id), words, None, Control::Checkbox)
}

pub(super) const SCREENS: &[RowSpec] = &[
    row(RowId::ScreenMap, copy::SCREEN_MAP, None, Control::ScreenMap),
    row(RowId::ScreenBar, copy::SCREEN_BAR, None, Control::Switch),
    row(RowId::ScreenEdge, copy::SCREEN_EDGE, None, Control::EdgeCross),
    row(
        RowId::ScreenThickness,
        copy::SCREEN_THICKNESS,
        None,
        Control::Segmented(copy::SCREEN_THICKNESS_CHOICES),
    ),
    row(
        RowId::ScreenWidth,
        copy::SCREEN_WIDTH,
        None,
        Control::Segmented(copy::SCREEN_WIDTH_CHOICES),
    ),
    row(
        RowId::ScreenForm,
        copy::SCREEN_FORM,
        None,
        Control::Segmented(copy::SCREEN_FORM_CHOICES),
    ),
    row(
        RowId::ScreenContent,
        copy::SCREEN_CONTENT,
        None,
        Control::Radio(copy::CONTENT_CHOICES),
    ),
    module(BarModule::StartButton, copy::MODULE_START_BUTTON),
    module(BarModule::Hives, copy::MODULE_HIVES),
    module(BarModule::Windows, copy::MODULE_WINDOWS),
    module(BarModule::Media, copy::MODULE_MEDIA),
    module(BarModule::Telemetry, copy::MODULE_TELEMETRY),
    module(BarModule::Tray, copy::MODULE_TRAY),
    module(BarModule::QuickSettings, copy::MODULE_QUICK_SETTINGS),
    module(BarModule::Clock, copy::MODULE_CLOCK),
    module(BarModule::Date, copy::MODULE_DATE),
    module(BarModule::Bell, copy::MODULE_BELL),
    row(
        RowId::ScreenWindows,
        copy::SCREEN_WINDOWS,
        None,
        Control::Radio(copy::SCREEN_WINDOWS_CHOICES),
    ),
    row(
        RowId::ScreenVisibility,
        copy::SCREEN_VISIBILITY,
        None,
        Control::Segmented(copy::VISIBILITY_CHOICES),
    ),
    row(
        RowId::RevealDelay,
        copy::REVEAL_DELAY,
        None,
        Control::Segmented(copy::REVEAL_DELAY_CHOICES),
    ),
    row(
        RowId::HideDelay,
        copy::HIDE_DELAY,
        None,
        Control::Segmented(copy::HIDE_DELAY_CHOICES),
    ),
    row(
        RowId::HiddenLook,
        copy::HIDDEN_LOOK,
        None,
        Control::Segmented(copy::HIDDEN_LOOK_CHOICES),
    ),
    row(RowId::CorridorOnLine, copy::CORRIDOR_ON_LINE, None, Control::Switch),
    row(RowId::AttentionReveal, copy::ATTENTION_REVEAL, None, Control::Switch),
    row(
        RowId::IslandsReveal,
        copy::ISLANDS_REVEAL,
        None,
        Control::Segmented(copy::ISLANDS_REVEAL_CHOICES),
    ),
    row(RowId::KeepStatusVisible, copy::KEEP_STATUS_VISIBLE, None, Control::Switch),
    row(
        RowId::EdgeEverywhere,
        copy::EDGE_EVERYWHERE,
        None,
        Control::Button(copy::EDGE_EVERYWHERE_BUTTON),
    ),
    row(
        RowId::NewScreens,
        copy::NEW_SCREENS,
        Some(SettingKey::NewScreens),
        Control::Radio(copy::NEW_SCREENS_CHOICES),
    ),
    row(
        RowId::HotkeyScreen,
        copy::HOTKEY_SCREEN,
        Some(SettingKey::HotkeyScreen),
        Control::Radio(copy::HOTKEY_SCREEN_CHOICES),
    ),
    row(RowId::Fullscreen, copy::FULLSCREEN, None, Control::Note),
    row(RowId::NotConnected, copy::NOT_CONNECTED, None, Control::Lines),
];

/// Whether `id` is a row about the selected screen alone.
pub(in crate::ui) fn is_screen_row(id: RowId) -> bool {
    matches!(
        id,
        RowId::ScreenBar
            | RowId::ScreenEdge
            | RowId::ScreenThickness
            | RowId::ScreenWidth
            | RowId::ScreenForm
            | RowId::ScreenContent
            | RowId::ScreenModule(_)
            | RowId::ScreenWindows
            | RowId::ScreenVisibility
            | RowId::RevealDelay
            | RowId::HideDelay
            | RowId::HiddenLook
            | RowId::CorridorOnLine
            | RowId::AttentionReveal
            | RowId::IslandsReveal
            | RowId::KeepStatusVisible
    )
}

/// The bar key a screen row writes, which `config.ini` may lock.
pub(in crate::ui) fn bar_key_of(id: RowId) -> Option<BarKey> {
    Some(match id {
        RowId::ScreenBar => BarKey::Enabled,
        RowId::ScreenEdge => BarKey::Edge,
        RowId::ScreenThickness => BarKey::Thickness,
        RowId::ScreenWidth => BarKey::Width,
        RowId::ScreenForm => BarKey::Form,
        RowId::ScreenContent => BarKey::Profile,
        RowId::ScreenModule(_) => BarKey::Zones,
        RowId::ScreenWindows => BarKey::WindowScope,
        RowId::ScreenVisibility => BarKey::Visibility,
        RowId::RevealDelay => BarKey::RevealDelay,
        RowId::HideDelay => BarKey::HideDelay,
        RowId::HiddenLook => BarKey::HiddenLook,
        RowId::CorridorOnLine => BarKey::CorridorOnLine,
        RowId::AttentionReveal => BarKey::AttentionReveal,
        RowId::IslandsReveal => BarKey::IslandsReveal,
        RowId::KeepStatusVisible => BarKey::KeepStatusVisible,
        _ => return None,
    })
}

/// Whether `id` is a screen row whose first option is the general value:
/// its key inherits a setting every bar shares.
pub(in crate::ui) fn inherits(id: RowId) -> bool {
    bar_key_of(id).and_then(BarKey::singleton).is_some()
}

/// Whether row `id` shows with screen `screen` selected.
pub(in crate::ui) fn row_shown(model: &SettingsModel, screen: usize, id: RowId) -> bool {
    if let Some(shown) = super::taskbar_page::taskbar_row_shown(model, id) {
        return shown;
    }
    let bar = model.screens.get(screen).map(|line| &line.bar);
    match id {
        RowId::NotConnected => !model.remembered.is_empty(),
        RowId::StartEmpty => model.start_seed,
        RowId::Handover => model.handover.is_some(),
        RowId::ExportParts | RowId::ExportLines | RowId::ExportSave | RowId::ExportCancel => {
            model.export_review.is_some()
        }
        RowId::ImportMode => model.import_preview.as_ref().is_some_and(|preview| preview.has_pages),
        RowId::ImportConfirm => model
            .import_preview
            .as_ref()
            .is_some_and(|preview| preview.can_import),
        RowId::ImportLines | RowId::ImportCancel => model.import_preview.is_some(),
        // The Windows key rows matter only while Hexway holds the taskbar's
        // place: the hook exists only then.
        RowId::WinKeyStart
        | RowId::WinKeyShortcuts
        | RowId::LeaveWinKeyTo
        | RowId::WinKeyAdministrator
        | RowId::WinKeyWatched => super::taskbar_page::replaces(model),
        RowId::ScreenThickness => bar.is_some_and(|bar| bar.edge.is_horizontal()),
        RowId::ScreenWidth => bar.is_some_and(|bar| !bar.edge.is_horizontal()),
        RowId::ScreenModule(_) => bar.is_some_and(|bar| bar.profile == BarProfile::Custom),
        RowId::RevealDelay
        | RowId::HideDelay
        | RowId::HiddenLook
        | RowId::CorridorOnLine
        | RowId::AttentionReveal => {
            bar.is_some_and(|bar| bar.pop_out.visibility == BarVisibility::PopOut)
        }
        RowId::IslandsReveal | RowId::KeepStatusVisible => bar.is_some_and(|bar| {
            bar.pop_out.visibility == BarVisibility::PopOut && bar.form == BarForm::Islands
        }),
        RowId::EdgeEverywhere => bar.is_some() && model.screens.len() > 1,
        id if is_screen_row(id) => bar.is_some(),
        _ => true,
    }
}
