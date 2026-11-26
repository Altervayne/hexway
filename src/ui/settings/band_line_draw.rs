//! One line of the side panel's list drawn: its grip, its glyph and name (an
//! icon set in under its row, an empty row saying actions can be dragged in,
//! a divider as a rule, an unreadable item quiet), and while it has the
//! focus, its tools, the one under the pointer or the focus named after the
//! line's words when there is room.

// -- Crate Imports --
use super::SettingsView;
use super::band_menu::chip_glyph;
use super::band_model::BandLine;
use super::band_tools::{BandTool, line_tools};
use super::copy;
use super::target::Target;
use crate::config::BandEntry;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::draw_focus_ring;
use crate::ui::glyphs::{draw_listed_glyph, glyph_edit, side_glyphs};

/// How far an icon's line sits in under its row's head.
const ICON_INDENT: f32 = 24.0;
/// A tool's square, and the gap between two.
const TOOL_SIDE: f32 = 24.0;
const TOOL_GAP: f32 = 4.0;
/// The grip's dots, by column and rise from the line's middle.
const GRIP: [(f32, f32); 6] = [(0.0, -4.0), (4.0, -4.0), (0.0, 0.0), (4.0, 0.0), (0.0, 4.0), (4.0, 4.0)];

/// How far the mark of where a drop lands sits in when an action joins an
/// icon row: among its icons.
pub(in crate::ui) const JOIN_INDENT: f32 = ICON_INDENT;

impl SettingsView {
    /// The line `at` in `row`. A `quiet` line (lifted, or under a drag)
    /// takes no input.
    pub(in crate::ui) fn draw_band_line(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: LogicalRect,
        at: usize,
        quiet: bool,
    ) -> Result<(), RenderError> {
        let Some(line) = self.model.band.get(at).cloned() else {
            return Ok(());
        };
        let locked = self.band_locked();
        let target = Target::BandRow(at);
        let hovered = self.hover == Some(target) && !quiet;
        if hovered {
            context.fill_shape(&self.plate(row, 6.0), Fill::Solid(palette.surface_control))?;
        }
        let center = (row.top + row.bottom) / 2.0;
        let grip_ink = if hovered { palette.text_secondary } else { palette.text_tertiary };
        if !locked && !matches!(line, BandLine::Icon { .. } | BandLine::Unreadable(_)) {
            for (column, rise) in GRIP {
                let dot = LogicalRect {
                    left: row.left + 12.0 + column,
                    top: center + rise - 1.0,
                    right: row.left + 14.0 + column,
                    bottom: center + rise + 1.0,
                };
                context.fill_rect(dot, grip_ink)?;
            }
        }
        let readable = line.choice().is_none_or(|choice| choice.item.is_some());
        let ink = if locked || !readable || matches!(line, BandLine::Unreadable(_)) {
            palette.text_disabled
        } else {
            palette.text_primary
        };
        let indent = if matches!(line, BandLine::Icon { .. }) { ICON_INDENT } else { 0.0 };
        let glyph = LogicalRect {
            left: row.left + 32.0 + indent,
            top: center - 10.0,
            right: row.left + 52.0 + indent,
            bottom: center + 10.0,
        };
        let focused = matches!(self.focus, Some(Target::BandRow(line_at) | Target::BandTool(line_at, _)) if line_at == at);
        let tools = if focused && !quiet && !locked { line_tools(&line) } else { &[] };
        let tools_left = row.right - 8.0 - tools.len() as f32 * (TOOL_SIDE + TOOL_GAP) + TOOL_GAP;
        let label_box = LogicalRect {
            left: row.left + 60.0 + indent,
            right: tools_left - 8.0,
            ..row
        };
        // A quick command or routine gone comes named as such.
        let record = line.choice().is_some_and(|choice| matches!(choice.entry, BandEntry::Command(_) | BandEntry::Routine(_)));
        let label = match &line {
            BandLine::Action { choice, .. } | BandLine::Icon { choice, .. } if readable || record => choice.label.clone(),
            BandLine::Action { choice, .. } | BandLine::Icon { choice, .. } => {
                self.catalog.fill(copy::BAND_CHIP_UNAVAILABLE, [&choice.label])
            }
            BandLine::IconRow { .. } => self.catalog.text(copy::BAND_ICON_ROW).to_owned(),
            BandLine::Divider { .. } => String::new(),
            BandLine::Unreadable(text) => self.catalog.fill(copy::BAND_CHIP_UNAVAILABLE, [text]),
        };
        match &line {
            BandLine::Action { choice, .. } | BandLine::Icon { choice, .. } => {
                draw_listed_glyph(context, chip_glyph(choice), glyph, ink, &palette.logo, self.finish())?;
            }
            BandLine::IconRow { .. } => draw_listed_glyph(context, &side_glyphs::ICON_ROW, glyph, ink, &palette.logo, self.finish())?,
            BandLine::Divider { .. } => {
                let pixel = context.dpi_scale().device_pixel();
                let rule = LogicalRect { left: glyph.left, top: center, right: label_box.right, bottom: center + pixel };
                context.fill_rect(rule, palette.stroke_subtle)?;
            }
            BandLine::Unreadable(_) => draw_listed_glyph(context, &glyph_edit::CLOSE, glyph, ink, &palette.logo, self.finish())?,
        }
        context.draw_text(&label, TextStyle::Body, label_box, ink, TextAlignment::Leading)?;
        let mut label_end = label_box.left + context.measure_text(&label, TextStyle::Body).width;
        if matches!(line, BandLine::IconRow { empty: true, .. }) {
            let words = self.catalog.text(copy::BAND_DRAG_ACTIONS_HERE);
            let quiet_box = LogicalRect { left: label_end + 12.0, ..label_box };
            context.draw_text(words, TextStyle::Caption, quiet_box, palette.text_tertiary, TextAlignment::Leading)?;
            label_end = quiet_box.left + context.measure_text(words, TextStyle::Caption).width;
        }
        if self.shows_focus(target) {
            draw_focus_ring(context, palette, self.style, row, 6.0)?;
        }
        if locked || quiet {
            return Ok(());
        }
        let right = if tools.is_empty() { row.right } else { tools_left - TOOL_GAP };
        self.hits.push((LogicalRect { right, ..row }, target));
        self.draw_band_tools(context, palette, (row, tools_left, label_end), (at, &line), tools)
    }

    /// `tools`, the focused line's, from `tools_left`, and the name of the
    /// one the pointer or the focus rests on, after the line's words when
    /// there is room.
    fn draw_band_tools(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (row, tools_left, label_end): (LogicalRect, f32, f32),
        (at, line): (usize, &BandLine),
        tools: &[BandTool],
    ) -> Result<(), RenderError> {
        let center = (row.top + row.bottom) / 2.0;
        let mut named = None;
        for (place, tool) in tools.iter().enumerate() {
            let left = tools_left + place as f32 * (TOOL_SIDE + TOOL_GAP);
            let tool_box = LogicalRect {
                left,
                top: center - TOOL_SIDE / 2.0,
                right: left + TOOL_SIDE,
                bottom: center + TOOL_SIDE / 2.0,
            };
            let target = Target::BandTool(at, *tool);
            if self.hover == Some(target) {
                context.fill_shape(&self.plate(tool_box, 4.0), Fill::Solid(palette.plate_hover))?;
                named = Some(*tool);
            }
            let glyph = LogicalRect {
                left: tool_box.left + 6.0,
                top: tool_box.top + 6.0,
                right: tool_box.right - 6.0,
                bottom: tool_box.bottom - 6.0,
            };
            draw_listed_glyph(context, tool.glyph(), glyph, palette.text_secondary, &palette.logo, self.finish())?;
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, tool_box, 4.0)?;
                named = Some(*tool);
            }
            self.hits.push((tool_box, target));
        }
        let Some(tool) = named else {
            return Ok(());
        };
        let name = self.catalog.text(tool.name(line));
        let room = LogicalRect { left: label_end + 12.0, right: tools_left - 8.0, ..row };
        if room.width() < context.measure_text(name, TextStyle::Caption).width {
            return Ok(());
        }
        context.draw_text(name, TextStyle::Caption, room, palette.text_secondary, TextAlignment::Trailing)
    }
}
