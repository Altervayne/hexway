//! The rows that wait on the Form. While it is Dock, a dock and its top bar take
//! their edge, size, alignment and visibility from the form, so those rows
//! write nothing and the saved values apply again under another form. A
//! screen's own rows follow that screen; a row every bar shares waits once no
//! shown bar is left to use it. Where Start sits on a dock waits the other way
//! round, while no screen is one.

// -- Crate Imports --
use super::model::SettingsModel;
use super::rows::RowId;
use crate::config::{BarForm, Detail};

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

/// Whether row `id` waits on the dock form, the screen at `screen` selected
/// on the Screens page.
pub(super) fn waits_on_dock(model: &SettingsModel, screen: usize, id: RowId) -> bool {
    match id {
        RowId::DockStart => !some_bar_docks(model),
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
        | RowId::EdgeEverywhere => model.screens.get(screen).is_some_and(|line| line.bar.is_dock_form()),
        _ => false,
    }
}
