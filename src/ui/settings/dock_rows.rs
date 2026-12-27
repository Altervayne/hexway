//! The rows that wait on the Form. While it is Dock, a dock and its top bar take
//! their edge, size, alignment and visibility from the form, so those rows
//! write nothing and the saved values apply again under another form. A
//! screen's own rows follow that screen; a row every bar shares waits once no
//! shown bar is left to use it. Where Start sits on a dock, its icons' growth,
//! its way of making room, the shelf and the app's menus wait the other way
//! round, while no screen is one.

// Submodules.
#[cfg(test)]
mod shelf_row_tests;
#[cfg(test)]
mod app_menus_row_tests;

// -- Crate Imports --
use super::copy;
use super::model::SettingsModel;
use super::rows::RowId;
use crate::config::{BarForm, Detail, MotionSetting};
use crate::locale::TextKey;

/// Why a dock's icons stay at their size while the settings let them grow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagnifyRest {
    /// Windows' own animation effects are off.
    WindowsAnimations,
    /// Energy saver is on, and calms Hexway.
    EnergySaver,
    ContrastTheme,
    /// No graphics card draws Hexway.
    SoftwareRenderer,
}

/// Whether no shown bar takes what the general rows set: every one is in
/// dock form, or, with none shown, the general form is Dock.
fn every_bar_docks(model: &SettingsModel) -> bool {
    let mut shown = model.screens.iter().filter(|line| line.bar.enabled).peekable();
    match shown.peek() {
        Some(_) => shown.all(|line| line.bar.is_dock_form()),
        None => model.settings.look.form == BarForm::Dock,
    }
}

/// Whether some shown bar is in dock form, or, with none shown, the general
/// form is Dock.
fn some_bar_docks(model: &SettingsModel) -> bool {
    let mut shown = model.screens.iter().filter(|line| line.bar.enabled).peekable();
    match shown.peek() {
        Some(_) => shown.any(|line| line.bar.is_dock_form()),
        None => model.settings.look.form == BarForm::Dock,
    }
}

/// Whether row `id` is a dock's own.
pub(super) fn needs_a_dock(id: RowId) -> bool {
    matches!(id, RowId::DockStart | RowId::Magnification | RowId::DockRoom | RowId::Shelf | RowId::AppMenus)
}

/// Why a dock stays out whatever its way of making room says: Windows' own
/// taskbar hides on its edge.
pub(super) fn dock_cannot_hide(model: &SettingsModel) -> Option<TextKey> {
    let refused = model.screens.iter().any(|line| line.bar.dock.hides && line.bar.is_dock_form() && line.pop_out_refused);
    refused.then_some(copy::POP_OUT_TASKBAR_SLOT)
}

/// Why a dock's icons do not grow now, whatever their own switch says: the
/// motion setting first, being the one Hexway holds.
pub(super) fn magnification_rests(model: &SettingsModel) -> Option<TextKey> {
    if model.settings.motion != MotionSetting::FollowWindows {
        return Some(copy::MAGNIFICATION_MOTION);
    }
    model.magnify_rest.map(|rest| match rest {
        MagnifyRest::WindowsAnimations => copy::MAGNIFICATION_WINDOWS,
        MagnifyRest::EnergySaver => copy::MAGNIFICATION_SAVER,
        MagnifyRest::ContrastTheme => copy::MAGNIFICATION_CONTRAST,
        MagnifyRest::SoftwareRenderer => copy::MAGNIFICATION_SOFTWARE,
    })
}

/// Whether row `id` waits on the dock form, the screen at `screen` selected
/// on the Screens page.
pub(super) fn waits_on_dock(model: &SettingsModel, screen: usize, id: RowId) -> bool {
    match id {
        _ if needs_a_dock(id) => !some_bar_docks(model),
        RowId::Thickness
        | RowId::Width
        | RowId::Detail(Detail::HexagonIsland)
        | RowId::Alignment
        | RowId::WindowButtons
        | RowId::WideExpand
        | RowId::ShowDesktopButton => every_bar_docks(model),
        RowId::ScreenEdge
        | RowId::ScreenThickness
        | RowId::ScreenWidth
        | RowId::ScreenAlignment
        | RowId::ScreenVisibility
        | RowId::CorridorOnLine
        | RowId::EdgeEverywhere => model.screens.get(screen).is_some_and(|line| line.bar.is_dock_form()),
        _ => false,
    }
}
