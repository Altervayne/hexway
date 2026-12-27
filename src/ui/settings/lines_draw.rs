//! A list row's lines: every `config.ini` lock with the line that sets it,
//! every folder Hexway uses, each with its Open, every screen remembered
//! while it is not connected, each with its Forget, the apps left out of the
//! clipboard history and those open now, an export's parts, each
//! with the word that takes it or leaves it. What an export or an import
//! carries is drawn by `review_lines`.

// -- Crate Imports --
use super::SettingsView;
use super::control_size::LINE_ROW;
use super::copy;
use super::layout::RowLayout;
use super::model::RememberedScreen;
use super::review_lines::review_lines;
use super::row_controls::RowButton;
use super::rows::RowId;
use super::screen_values::profile_name;
use super::target::Target;
use crate::config::{BarProfile, DockEdge};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, button_width};

impl SettingsView {
    /// A list row's lines, each with its action.
    pub(in crate::ui) fn draw_lines(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let id = row.spec.id;
        if review_lines(&self.model, id).is_some_and(|lines| !lines.is_empty()) {
            return self.draw_review_lines(context, palette, id, bounds);
        }
        let catalog = self.catalog;
        let open = catalog.text(copy::OPEN);
        let (listed, none) = match super::module_rows::lines(&self.model, id, catalog) {
            Some((lines, none)) => (Some(lines), none),
            None => (None, catalog.text(copy::NO_LOCKS)),
        };
        let lines: Vec<(String, String, &str)> = match id {
            _ if listed.is_some() => listed.unwrap_or_default(),
            RowId::NotConnected => self
                .model
                .remembered
                .iter()
                .map(|screen| {
                    let forget = catalog.text(copy::FORGET);
                    (remembered_line(screen, catalog), String::new(), forget)
                })
                .collect(),
            RowId::ExportParts => super::get_started::export_part_lines(&self.model, catalog),
            RowId::Locks => self
                .model
                .settings
                .locks()
                .iter()
                .map(|lock| {
                    let number = lock.line_number.to_string();
                    (
                        lock.text(),
                        catalog.fill(copy::LINE_NUMBER, [&number]),
                        open,
                    )
                })
                .collect(),
            _ => self
                .model
                .folders
                .iter()
                .map(|folder| {
                    (
                        catalog.text(folder.kind.name()).to_owned(),
                        folder.path.clone(),
                        open,
                    )
                })
                .collect(),
        };
        if lines.is_empty() {
            let line = LogicalRect {
                bottom: bounds.top + LINE_ROW,
                ..bounds
            };
            return context.draw_text(
                none,
                TextStyle::Caption,
                line,
                palette.text_tertiary,
                TextAlignment::Leading,
            );
        }
        for (index, (text, detail, action)) in lines.iter().enumerate() {
            let top = bounds.top + index as f32 * LINE_ROW;
            let line = LogicalRect {
                top,
                bottom: top + LINE_ROW,
                ..bounds
            };
            let mut words_right = line.right;
            if !action.is_empty() {
                let action_width = button_width(context, action, true);
                let button = LogicalRect {
                    left: line.right - action_width,
                    top: top + 6.0,
                    right: line.right,
                    bottom: top + 30.0,
                };
                self.draw_row_button(
                    context,
                    palette,
                    button,
                    RowButton {
                        label: action,
                        target: Target::Line(id, index),
                        kind: ButtonKind::Plain,
                        disabled: false,
                    },
                )?;
                words_right = button.left - 12.0;
            }
            let words = LogicalRect {
                right: words_right,
                bottom: top + 20.0,
                top: top + 2.0,
                ..line
            };
            context.draw_text(
                text,
                TextStyle::Caption,
                words,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
            let under = LogicalRect {
                top: top + 18.0,
                bottom: top + 34.0,
                ..words
            };
            context.draw_text(
                detail,
                TextStyle::Caption,
                under,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
        }
        Ok(())
    }
}

/// A remembered screen's line: its name, its content and its edge.
fn remembered_line(screen: &RememberedScreen, catalog: &Catalog) -> String {
    let name = screen
        .name
        .clone()
        .unwrap_or_else(|| catalog.text(copy::SOME_SCREEN).to_owned());
    let content = catalog.text(profile_name(screen.profile.unwrap_or(BarProfile::Secondary)));
    let edge = match screen.edge.unwrap_or(DockEdge::DEFAULT) {
        DockEdge::Top => copy::EDGES_IN_SENTENCE[0],
        DockEdge::Bottom => copy::EDGES_IN_SENTENCE[1],
        DockEdge::Left => copy::EDGES_IN_SENTENCE[2],
        DockEdge::Right => copy::EDGES_IN_SENTENCE[3],
    };
    let edge = catalog.text(edge);
    catalog.fill(copy::REMEMBERED, [&name, content, edge])
}
