//! One part of a page's card, measured and drawn: a one-line fact (36 DIP
//! at least, its lines wrapped, led by the critical cross or the reason
//! hexagon, with a refusal and its Try again, or paths, under it) and a
//! checkbox row (56 DIP at least, its help under the label, a state line
//! led by the reason hexagon under that, a size before the checkbox, the
//! info button after the label and its sheet under the row when open).
//! Wrapping goes through the shared word breaker; nothing here is cut off.

// -- Crate Imports --
use super::InstallerView;
use super::page::{LineLook, Part};
use super::sheet_draw::{SHEET_INSET, SHEET_PADDING};
use super::target::Target;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, ShapeAxis, TextAlignment,
    TextStyle,
};
use crate::ui::controls::{CHECKBOX_SIDE, draw_checkbox, wrap};
use crate::ui::glyphs::glyph_edit;

/// A line's padding and shortest height; a row's.
const LINE_PADDING: (f32, f32) = (16.0, 8.0);
const LINE_LEAST: f32 = 36.0;
const ROW_PADDING: (f32, f32) = (16.0, 10.0);
const ROW_LEAST: f32 = 56.0;
/// The room a line's leading glyph takes.
const LEAD_GLYPH: f32 = 20.0;
pub(super) const BODY_LINE: f32 = 20.0;
pub(super) const CAPTION_LINE: f32 = 16.0;
/// A row's help stays this narrow, as the settings rows' does.
const HELP_WIDEST: f32 = 400.0;
/// A row's state line sits this far in, after its hexagon; its size this
/// far before the checkbox.
const STATE_INDENT: f32 = 18.0;
const SIZE_GAP: f32 = 12.0;
/// Try again after a refusal: its padding and the gap before it.
const ACTION_PADDING: f32 = 6.0;
const ACTION_GAP: f32 = 8.0;

/// Lines of `text` in `style`, wrapped to `width`.
pub(super) fn lines_of(context: &RenderContext<'_>, text: &str, style: TextStyle, width: f32) -> Vec<String> {
    let measure = |line: &str| context.measure_text(line, style).width;
    wrap(&measure, text, width)
}

/// Draw `lines` from `top`, one every `pitch`.
fn draw_lines(
    context: &mut RenderContext<'_>,
    lines: &[String],
    (style, pitch, ink): (TextStyle, f32, crate::render::Color),
    (left, top, right): (f32, f32, f32),
) -> Result<f32, RenderError> {
    for (index, text) in lines.iter().enumerate() {
        let line_top = top + index as f32 * pitch;
        let bounds = LogicalRect { left, top: line_top, right, bottom: line_top + pitch };
        context.draw_text(text, style, bounds, ink, TextAlignment::Leading)?;
    }
    Ok(top + lines.len() as f32 * pitch)
}

/// The width a refusal's Try again takes.
fn action_width(context: &RenderContext<'_>, label: &str) -> f32 {
    (context.measure_text(label, TextStyle::Caption).width + ACTION_PADDING * 2.0).ceil()
}

impl InstallerView {
    /// How tall `part` draws at `width`.
    pub(super) fn part_height(&self, context: &RenderContext<'_>, part: &Part, width: f32) -> f32 {
        match part {
            Part::Line { text, look, refusal, paths } => {
                let room = width - LINE_PADDING.0 * 2.0 - lead_room(*look);
                let mut height = lines_of(context, text, TextStyle::Body, room).len() as f32 * BODY_LINE;
                if let Some(refusal) = refusal {
                    height += 2.0 + self.refusal_lines(context, refusal, room, true).len().max(1) as f32 * BODY_LINE;
                }
                for path in paths {
                    height += lines_of(context, path, TextStyle::Caption, room).len() as f32 * CAPTION_LINE;
                }
                (height + LINE_PADDING.1 * 2.0).max(LINE_LEAST)
            }
            Part::Row { help, state, sheet, .. } => {
                let help_height = under_label_height(context, help, state.as_deref(), row_text_room(width));
                let row = (ROW_PADDING.1 * 2.0 + BODY_LINE + help_height).max(ROW_LEAST);
                row + if *sheet { self.sheet_height(context, width) + SHEET_PADDING } else { 0.0 }
            }
            Part::Where { .. } => self.where_height(context, part, width),
            Part::Check { .. } => self.check_height(context, part, width),
        }
    }

    /// The refusal's lines beside its cross, and before its Try again when
    /// it has one.
    pub(super) fn refusal_lines(&self, context: &RenderContext<'_>, refusal: &str, room: f32, try_again: bool) -> Vec<String> {
        let action = if try_again { action_width(context, self.catalog.text(super::copy::TRY_AGAIN)) + ACTION_GAP } else { 0.0 };
        lines_of(context, refusal, TextStyle::Caption, room - 18.0 - action)
    }

    /// Draw `part` in `bounds`, recording its targets.
    pub(super) fn draw_part(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        part: &Part,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        match part {
            Part::Line { text, look, refusal, paths } => {
                let top = bounds.top + LINE_PADDING.1;
                let left = bounds.left + LINE_PADDING.0;
                let text_left = left + lead_room(*look);
                let right = bounds.right - LINE_PADDING.0;
                let ink = match look {
                    LineLook::Plain | LineLook::Reason => palette.text_primary,
                    LineLook::Quiet => palette.text_secondary,
                    LineLook::Critical => palette.status_critical,
                };
                self.draw_lead_glyph(context, palette, *look, left, top + BODY_LINE / 2.0)?;
                let lines = lines_of(context, text, TextStyle::Body, right - text_left);
                let mut below = draw_lines(context, &lines, (TextStyle::Body, BODY_LINE, ink), (text_left, top, right))?;
                if let Some(refusal) = refusal {
                    below = self.draw_refusal(context, palette, refusal, (text_left, below + 2.0, right), true)?;
                }
                for path in paths {
                    let lines = lines_of(context, path, TextStyle::Caption, right - text_left);
                    let style = (TextStyle::Caption, CAPTION_LINE, palette.text_secondary);
                    below = draw_lines(context, &lines, style, (text_left, below, right))?;
                }
                Ok(())
            }
            Part::Row { label, help, check, on, disabled, info, sheet, size, state } => {
                let left = bounds.left + ROW_PADDING.0;
                let right = bounds.right - ROW_PADDING.0;
                let room = row_text_room(bounds.width());
                let label_ink = if *disabled { palette.text_tertiary } else { palette.text_primary };
                let help_ink = if *disabled { palette.text_tertiary } else { palette.text_secondary };
                let help_height = under_label_height(context, help, state.as_deref(), room);
                let row_height = (ROW_PADDING.1 * 2.0 + BODY_LINE + help_height).max(ROW_LEAST);
                let text_top = bounds.top + (row_height - BODY_LINE - help_height) / 2.0;
                let label_box = LogicalRect { left, top: text_top, right: left + room, bottom: text_top + BODY_LINE };
                context.draw_text(label, TextStyle::Body, label_box, label_ink, TextAlignment::Leading)?;
                if *info {
                    let label_width = context.measure_text(label, TextStyle::Body).width.ceil();
                    self.draw_info(context, palette, left + label_width + 4.0, text_top + BODY_LINE / 2.0, *sheet)?;
                }
                let mut below = text_top + BODY_LINE;
                for line in help {
                    let lines = lines_of(context, line, TextStyle::Caption, room);
                    below = draw_lines(context, &lines, (TextStyle::Caption, CAPTION_LINE, help_ink), (left, below + 4.0, left + room))?;
                }
                if let Some(state) = state {
                    // What the box as it stands does, after the reason hexagon.
                    self.draw_lead_glyph(context, palette, LineLook::Reason, left, below + 4.0 + CAPTION_LINE / 2.0)?;
                    let lines = lines_of(context, state, TextStyle::Caption, room - STATE_INDENT);
                    let style = (TextStyle::Caption, CAPTION_LINE, help_ink);
                    draw_lines(context, &lines, style, (left + STATE_INDENT, below + 4.0, left + room))?;
                }
                let center = bounds.top + row_height / 2.0;
                let box_ = LogicalRect {
                    left: right - CHECKBOX_SIDE,
                    top: center - CHECKBOX_SIDE / 2.0,
                    right,
                    bottom: center + CHECKBOX_SIDE / 2.0,
                };
                if let Some(size) = size {
                    let size_box = LogicalRect { left: left + room, right: box_.left - SIZE_GAP, ..box_ };
                    let size_box = LogicalRect { top: center - CAPTION_LINE / 2.0, bottom: center + CAPTION_LINE / 2.0, ..size_box };
                    context.draw_text(size, TextStyle::Caption, size_box, help_ink, TextAlignment::Trailing)?;
                }
                draw_checkbox(context, palette, self.style, box_, *on, *disabled)?;
                if !*disabled {
                    self.hits.push((box_, Target::Check(*check)));
                }
                if *sheet {
                    let sheet_bounds = LogicalRect {
                        left: bounds.left + SHEET_INSET,
                        top: bounds.top + row_height,
                        right: bounds.right - SHEET_INSET,
                        bottom: bounds.top + row_height + self.sheet_height(context, bounds.width()),
                    };
                    self.draw_sheet(context, palette, sheet_bounds)?;
                }
                Ok(())
            }
            Part::Where { .. } => self.draw_where(context, palette, part, bounds),
            Part::Check { .. } => self.draw_check(context, palette, part, bounds),
        }
    }

    /// The cross before a critical line, the hexagon before a reason.
    fn draw_lead_glyph(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        look: LineLook,
        left: f32,
        center: f32,
    ) -> Result<(), RenderError> {
        match look {
            LineLook::Critical => {
                let cross = LogicalRect { left, top: center - 6.0, right: left + 12.0, bottom: center + 6.0 };
                context.stroke_glyph(&glyph_edit::CLOSE, cross, palette.status_critical, self.finish())
            }
            LineLook::Reason => {
                let hexagon = Shape::Hexagon {
                    bounds: LogicalRect { left: left + 1.0, top: center - 6.0, right: left + 11.0, bottom: center + 6.0 },
                    point_depth: 3.0,
                    axis: ShapeAxis::Vertical,
                };
                context.outline_shape(&hexagon, palette.text_tertiary)
            }
            LineLook::Plain | LineLook::Quiet => Ok(()),
        }
    }

    /// A refusal under its line: the cross, the words, and Try again when
    /// trying again can help. Returns where it ends.
    pub(super) fn draw_refusal(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        refusal: &str,
        (left, top, right): (f32, f32, f32),
        try_again: bool,
    ) -> Result<f32, RenderError> {
        let lines = self.refusal_lines(context, refusal, right - left, try_again);
        let cross = LogicalRect { left, top: top + 4.0, right: left + 12.0, bottom: top + 16.0 };
        context.stroke_glyph(&glyph_edit::CLOSE, cross, palette.status_critical, self.finish())?;
        let text_left = left + 18.0;
        let style = (TextStyle::Caption, BODY_LINE, palette.status_critical);
        let below = draw_lines(context, &lines, style, (text_left, top, right))?;
        if !try_again {
            return Ok(below);
        }
        let last = lines.last().map_or(0.0, |line| context.measure_text(line, TextStyle::Caption).width.ceil());
        let label = self.catalog.text(super::copy::TRY_AGAIN);
        let action_left = text_left + last + ACTION_GAP;
        let action = LogicalRect {
            left: action_left,
            top: below - BODY_LINE,
            right: action_left + action_width(context, label),
            bottom: below,
        };
        let hovered = self.hover == Some(Target::TryAgainSpace);
        let plate = if hovered { palette.plate_hover } else { palette.surface_control };
        context.fill_shape(&self.plate(action, 4.0), Fill::Solid(plate))?;
        context.draw_text(label, TextStyle::Caption, action, palette.text_primary, TextAlignment::Center)?;
        self.hits.push((action, Target::TryAgainSpace));
        Ok(below)
    }

    /// A plate, rounded in premium and square in console.
    pub(super) fn plate(&self, bounds: LogicalRect, radius: f32) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius },
            BarStyle::Console => Shape::Rect(bounds),
        }
    }

    /// The glyph finish this style draws with.
    pub(super) fn finish(&self) -> GlyphFinish {
        match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        }
    }
}

/// The room a line's leading glyph takes.
fn lead_room(look: LineLook) -> f32 {
    match look {
        LineLook::Critical | LineLook::Reason => LEAD_GLYPH,
        LineLook::Plain | LineLook::Quiet => 0.0,
    }
}

/// The room a row's label and help take beside its checkbox.
fn row_text_room(width: f32) -> f32 {
    (width - ROW_PADDING.0 * 2.0 - CHECKBOX_SIDE - 16.0).min(HELP_WIDEST)
}

/// How tall a row's help lines and its state line draw under its label, in
/// `room`.
fn under_label_height(context: &RenderContext<'_>, help: &[String], state: Option<&str>, room: f32) -> f32 {
    let height = |text: &str, room: f32| 4.0 + lines_of(context, text, TextStyle::Caption, room).len() as f32 * CAPTION_LINE;
    let help_height: f32 = help.iter().map(|line| height(line, room)).sum();
    help_height + state.map_or(0.0, |state| height(state, room - STATE_INDENT))
}
