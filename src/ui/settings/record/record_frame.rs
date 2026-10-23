//! The editor window's two bands: the header over the content, holding the
//! record's name and the one thing that tries it now (Test run for a
//! routine, dimmed with its reason while it waits; Test for a quick
//! command; Bring forward for a hive), and the foot under it, holding the
//! status line with its Undo and Done, or Close once the record went.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use super::super::editor::RecordOpen;
use super::super::target::Target;
use crate::locale::TextKey;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, ButtonState, button_width, draw_button, draw_focus_ring};

/// Done's narrowest.
const DONE_NARROWEST: f32 = 72.0;
/// The room a reason's hexagon keeps before its words.
const REASON_MARK: f32 = 18.0;

impl SettingsView {
    /// The header band: the record's name, and its action at the right.
    pub(in crate::ui) fn draw_record_header(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let regions = self.regions();
        let header = regions.header;
        context.fill_rect(header, palette.surface_base)?;
        let scale = context.dpi_scale();
        let rule = LogicalRect {
            top: scale.snap(header.bottom) - scale.device_pixel(),
            bottom: scale.snap(header.bottom),
            ..header
        };
        context.fill_rect(rule, palette.stroke_subtle)?;
        if self.model.editor.view.gone {
            return Ok(());
        }
        let line = LogicalRect {
            left: regions.column_left,
            top: header.top + 14.0,
            right: regions.column_left + regions.column_width,
            bottom: header.top + 42.0,
        };
        let mut heading_right = line.right;
        if let Some(label) = self.header_action() {
            let label = self.catalog.text(label);
            let width = button_width(context, label, false);
            let middle = ((line.top + line.bottom) / 2.0).round();
            let button = LogicalRect {
                left: line.right - width,
                top: middle - BUTTON_HEIGHT / 2.0,
                right: line.right,
                bottom: middle + BUTTON_HEIGHT / 2.0,
            };
            let reason = self.header_reason();
            let target = Target::HeaderAction;
            let state = ButtonState {
                hovered: self.hover == Some(target),
                pressed: self.pressed == Some(target),
                disabled: reason.is_some(),
                small: false,
            };
            draw_button(context, palette, self.style, button, label, ButtonKind::Plain, state)?;
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, button, 6.0)?;
            }
            if reason.is_none() {
                self.hits.push((button, target));
            }
            heading_right = button.left - 16.0;
            if let Some(reason) = reason {
                heading_right = self.draw_header_reason(context, palette, (reason, button.left - 12.0), line)? - 16.0;
            }
        }
        let name = self.record_title_name();
        let heading = LogicalRect {
            right: heading_right.max(line.left),
            ..line
        };
        context.draw_text(&name, TextStyle::Heading, heading, palette.text_primary, TextAlignment::Leading)
    }

    /// The header's action for the record held: `None` while there is
    /// nothing to try yet.
    fn header_action(&self) -> Option<TextKey> {
        match self.record_open()? {
            RecordOpen::Hive(_) => Some(copy::HIVE_BRING_FORWARD_BUTTON),
            RecordOpen::Record(section) if section.starts_with("routine.") => Some(copy::TEST_RUN_BUTTON),
            RecordOpen::NewRoutine => Some(copy::TEST_RUN_BUTTON),
            RecordOpen::Record(_) => Some(copy::TEST_BUTTON),
            RecordOpen::NewCommand => None,
        }
    }

    /// Why the header's action waits, ending at `right` in `line`; returns
    /// where it starts.
    fn draw_header_reason(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (reason, right): (TextKey, f32),
        line: LogicalRect,
    ) -> Result<f32, RenderError> {
        let words = self.catalog.text(reason);
        let width = context.measure_text(words, TextStyle::Caption).width.ceil();
        let left = (right - width - REASON_MARK).max(line.left);
        let mark = LogicalRect { left, right: left + 12.0, ..line };
        self.draw_reason_mark(context, palette, mark)?;
        let text = LogicalRect { left: left + REASON_MARK, right, ..line };
        context.draw_text(words, TextStyle::Caption, text, palette.text_secondary, TextAlignment::Leading)?;
        Ok(left)
    }

    /// The foot band: the status line with its Undo, and Done, or Close
    /// once the record went.
    pub(in crate::ui) fn draw_record_foot(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        context.fill_rect(bounds, palette.surface_base)?;
        let scale = context.dpi_scale();
        let rule = LogicalRect {
            bottom: scale.snap(bounds.top) + scale.device_pixel(),
            top: scale.snap(bounds.top),
            ..bounds
        };
        context.fill_rect(rule, self.divider_ink(palette))?;
        let regions = self.regions();
        let right = regions.column_left + regions.column_width;
        let label = match self.model.editor.view.gone {
            true => self.catalog.text(copy::CLOSE_BUTTON),
            false => self.catalog.text(copy::DONE_BUTTON),
        };
        let width = button_width(context, label, false).max(DONE_NARROWEST);
        let middle = ((bounds.top + bounds.bottom) / 2.0).round();
        let done = LogicalRect {
            left: right - width,
            top: middle - BUTTON_HEIGHT / 2.0,
            right,
            bottom: middle + BUTTON_HEIGHT / 2.0,
        };
        // The status line's Undo comes before Done in the focus's order.
        if let Some(status) = self.status.clone() {
            let text = status.words.render(self.catalog);
            let room = LogicalRect {
                left: regions.column_left,
                right: done.left - 16.0,
                ..bounds
            };
            let width = context.measure_text(&text, TextStyle::Caption).width.ceil();
            context.draw_text(&text, TextStyle::Caption, room, palette.text_secondary, TextAlignment::Leading)?;
            if status.undo_step().is_some() {
                let undo = LogicalRect {
                    left: (room.left + width + 8.0).min(room.right),
                    top: middle - 10.0,
                    right: room.right,
                    bottom: middle + 10.0,
                };
                self.draw_text_action(context, palette, undo, self.catalog.text(copy::UNDO), Target::StatusAction)?;
            }
        }
        let target = Target::Done;
        let state = ButtonState {
            hovered: self.hover == Some(target),
            pressed: self.pressed == Some(target),
            ..ButtonState::default()
        };
        draw_button(context, palette, self.style, done, label, ButtonKind::Accent, state)?;
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, done, 6.0)?;
        }
        self.hits.push((done, target));
        Ok(())
    }
}
