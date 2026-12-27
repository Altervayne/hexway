//! About's Updates row: what the last check said, with the moment, and the
//! one or two buttons that go with it, and its switch, which stops the checks
//! nobody asked for. Both rows are there only while something looks for
//! updates. The window with a version's notes is `window`.

// Submodules.
#[cfg(test)]
mod row_tests;
mod window;

pub(super) use window::DetailsWindow;

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::layout::RowLayout;
use super::model::SettingsModel;
use super::row_controls::RowButton;
use super::rows::RowId;
use super::target::Target;
use crate::calendar::CivilDate;
use crate::config::Edit;
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, ShapeAxis, TextStyle};
use crate::ui::controls::ButtonKind;
use crate::ui::update::{
    AboutUpdates, CheckFailure, DETAILS, DOWNLOAD_PAGE, UPDATE, UpdateAct, WHAT_IS_NEW, moment_words,
};

/// The gap between the row's two buttons.
const GAP: f32 = 8.0;
/// The mark before a failed check, and the room it takes from its words.
const MARK: f32 = 8.0;
pub(super) const MARK_ROOM: f32 = 16.0;

/// What the rows show: the update's state for About, and the day it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UpdatesFacts {
    pub about: AboutUpdates,
    pub today: CivilDate,
}

/// One of the row's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct UpdateButton {
    act: UpdateAct,
    label: TextKey,
    accent: bool,
    disabled: bool,
}

/// The row's buttons, in order.
fn buttons(about: AboutUpdates) -> Vec<UpdateButton> {
    let button = |act, label| UpdateButton { act, label, accent: false, disabled: false };
    let check = button(UpdateAct::Check, copy::CHECK_FOR_UPDATES);
    let details = button(UpdateAct::Details, DETAILS);
    match about {
        AboutUpdates::NeverChecked | AboutUpdates::UpToDate { .. } | AboutUpdates::Failed { .. } => vec![check],
        AboutUpdates::Asking => vec![UpdateButton { disabled: true, ..check }],
        AboutUpdates::Found { under_way, .. } => {
            vec![details, UpdateButton { accent: true, disabled: under_way, ..button(UpdateAct::Update, UPDATE) }]
        }
        AboutUpdates::FoundElsewhere { .. } => vec![details, button(UpdateAct::DownloadPage, DOWNLOAD_PAGE)],
        AboutUpdates::Skipped { .. } => vec![details, check],
        AboutUpdates::Updated { .. } => vec![button(UpdateAct::WhatIsNew, WHAT_IS_NEW), check],
    }
}

/// The Updates row's line; `None` for any other row.
pub(super) fn help(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    let facts = model.updates.filter(|_| id == RowId::Updates)?;
    let when = |at| moment_words(catalog, at, facts.today);
    let text = |key: TextKey| catalog.text(key).to_owned();
    Some(match facts.about {
        AboutUpdates::NeverChecked => text(copy::UPDATES_NEVER),
        AboutUpdates::Asking => text(copy::UPDATES_ASKING),
        // With the checks off, an old answer is not said to hold now.
        AboutUpdates::UpToDate { at } if !model.settings.updates.check => catalog.fill(copy::UPDATES_LAST, [&when(at)]),
        AboutUpdates::UpToDate { at } => catalog.fill(copy::UPDATES_UP_TO_DATE, [&when(at)]),
        AboutUpdates::Found { version, at: Some(at), .. } => {
            catalog.fill(copy::UPDATES_FOUND, [&version.to_string(), &when(at)])
        }
        AboutUpdates::Found { version, at: None, .. } => catalog.fill(copy::UPDATES_AVAILABLE, [&version.to_string()]),
        AboutUpdates::FoundElsewhere { version } => catalog.fill(copy::UPDATES_ELSEWHERE, [&version.to_string()]),
        AboutUpdates::Skipped { version } => catalog.fill(copy::UPDATES_SKIPPED, [&version.to_string()]),
        AboutUpdates::Failed { at, why } => {
            let reason = match why {
                CheckFailure::NothingYet => return Some(text(copy::UPDATES_NOTHING_YET)),
                CheckFailure::NoConnection => copy::UPDATES_NO_CONNECTION,
                CheckFailure::ProxyPassword => copy::UPDATES_PROXY,
                CheckFailure::NotHexway => copy::UPDATES_NOT_SIGNED,
                CheckFailure::Stale => copy::UPDATES_STALE,
            };
            catalog.fill(copy::UPDATES_FAILED, [&when(at), catalog.text(reason)])
        }
        AboutUpdates::Updated { from, at } => catalog.fill(copy::UPDATES_UPDATED, [&from.to_string(), &when(at)]),
    })
}

/// Whether row `id` says that a check failed; no version there yet is no fault.
pub(super) fn check_failed(model: &SettingsModel, id: RowId) -> bool {
    let failed = |facts: UpdatesFacts| matches!(facts.about, AboutUpdates::Failed { why, .. } if why != CheckFailure::NothingYet);
    id == RowId::Updates && model.updates.is_some_and(failed)
}

/// Whether the switch is on; `None` for any other row.
pub(super) fn toggled(model: &SettingsModel, id: RowId) -> Option<bool> {
    (id == RowId::LookForUpdates).then_some(model.settings.updates.check)
}

/// The edit that turns the switch `on`; `None` for any other row.
pub(super) fn toggle_edit(id: RowId, on: bool) -> Option<Edit> {
    (id == RowId::LookForUpdates).then_some(Edit::LookForUpdates(on))
}

/// How wide the row's buttons run.
pub(super) fn buttons_width(model: &SettingsModel, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> f32 {
    let Some(facts) = model.updates else {
        return 0.0;
    };
    let widths = buttons(facts.about).into_iter().map(|button| button_width(button, measure, catalog) + GAP);
    (widths.sum::<f32>() - GAP).max(0.0)
}

fn button_width(button: UpdateButton, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> f32 {
    (measure(catalog.text(button.label), TextStyle::Caption) + 24.0).ceil()
}

impl SettingsView {
    /// The row's buttons in `bounds`.
    pub(super) fn draw_update_buttons(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(facts) = self.model.updates else {
            return Ok(());
        };
        let mut left = bounds.left;
        for button in buttons(facts.about) {
            let width = button_width(button, &|text, style| context.measure_text(text, style).width, self.catalog);
            let look = RowButton {
                label: self.catalog.text(button.label),
                target: Target::Update(button.act),
                kind: if button.accent { ButtonKind::Accent } else { ButtonKind::Plain },
                disabled: button.disabled,
            };
            self.draw_row_button(context, palette, LogicalRect { left, right: left + width, ..bounds }, look)?;
            left += width + GAP;
        }
        Ok(())
    }

    /// The mark of a failed check at the start of `line`, when `row` says one:
    /// how far its words move for it, and their ink.
    pub(super) fn draw_failed_check(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (row, first): (&RowLayout, bool),
        line: LogicalRect,
    ) -> Result<Option<f32>, RenderError> {
        if !check_failed(&self.model, row.spec.id) {
            return Ok(None);
        }
        if first {
            let middle = (line.top + line.bottom) / 2.0;
            let bounds = LogicalRect { top: middle - MARK / 2.0, right: line.left + MARK, bottom: middle + MARK / 2.0, ..line };
            let mark = Shape::Hexagon { bounds, point_depth: MARK / 4.0, axis: ShapeAxis::Horizontal };
            context.fill_shape(&mark, Fill::Solid(palette.status_critical))?;
        }
        Ok(Some(MARK_ROOM))
    }
}
