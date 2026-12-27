//! A checkbox row of a page's card, measured and drawn: 56 DIP at least, a
//! module's logo first, its help under the label, a state line led by the
//! reason hexagon under that, a size before the checkbox, the info button
//! after the label and its sheet under the row when open.

// -- Crate Imports --
use super::InstallerView;
use super::page::{LineLook, Part};
use super::part_draw::{BODY_LINE, CAPTION_LINE, draw_lines, lines_of};
use super::sheet_draw::{SHEET_INSET, SHEET_PADDING};
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{CHECKBOX_SIDE, draw_checkbox};
use crate::ui::glyphs::draw_module_logo;

const PADDING: (f32, f32) = (16.0, 10.0);
const LEAST: f32 = 56.0;
/// A row's help stays this narrow, as the settings rows' does.
const HELP_WIDEST: f32 = 400.0;
/// A module's logo before its row's label, and the gap after it.
const LOGO_SIDE: f32 = 24.0;
const LOGO_GAP: f32 = 12.0;
/// How far in the words of a row with a logo start.
pub(super) const LOGO_ROOM: f32 = LOGO_SIDE + LOGO_GAP;
/// A row's state line sits this far in, after its hexagon; its size this
/// far before the checkbox.
const STATE_INDENT: f32 = 18.0;
const SIZE_GAP: f32 = 12.0;

impl InstallerView {
    /// How tall the row `part` draws at `width`, its open sheet included.
    pub(super) fn row_height(&self, context: &RenderContext<'_>, part: &Part, width: f32) -> f32 {
        let Part::Row { logo, help, state, sheet, .. } = part else {
            return 0.0;
        };
        let help_height = under_label_height(context, help, state.as_deref(), text_room(width, logo.is_some()));
        let row = (PADDING.1 * 2.0 + BODY_LINE + help_height).max(LEAST);
        row + if *sheet { self.sheet_height(context, width) + SHEET_PADDING } else { 0.0 }
    }

    /// Draw the row `part` in `bounds`, recording its checkbox.
    pub(super) fn draw_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        part: &Part,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let Part::Row { logo, label, help, check, on, disabled, info, sheet, size, state } = part else {
            return Ok(());
        };
        let left = bounds.left + PADDING.0 + if logo.is_some() { LOGO_ROOM } else { 0.0 };
        let right = bounds.right - PADDING.0;
        let room = text_room(bounds.width(), logo.is_some());
        let label_ink = if *disabled { palette.text_tertiary } else { palette.text_primary };
        let help_ink = if *disabled { palette.text_tertiary } else { palette.text_secondary };
        let help_height = under_label_height(context, help, state.as_deref(), room);
        let row_height = (PADDING.1 * 2.0 + BODY_LINE + help_height).max(LEAST);
        let text_top = bounds.top + (row_height - BODY_LINE - help_height) / 2.0;
        let center = bounds.top + row_height / 2.0;
        if let Some(logo) = logo {
            let mark = LogicalRect {
                left: bounds.left + PADDING.0,
                top: center - LOGO_SIDE / 2.0,
                right: bounds.left + PADDING.0 + LOGO_SIDE,
                bottom: center + LOGO_SIDE / 2.0,
            };
            draw_module_logo(context, mark, *logo, &palette.logo, 1.0)?;
        }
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
}

/// The room a row's label and help take beside its checkbox, less its `logo`.
fn text_room(width: f32, logo: bool) -> f32 {
    let room = (width - PADDING.0 * 2.0 - CHECKBOX_SIDE - 16.0).min(HELP_WIDEST);
    room - if logo { LOGO_ROOM } else { 0.0 }
}

/// How tall a row's help lines and its state line draw under its label, in
/// `room`.
fn under_label_height(context: &RenderContext<'_>, help: &[String], state: Option<&str>, room: f32) -> f32 {
    let height = |text: &str, room: f32| 4.0 + lines_of(context, text, TextStyle::Caption, room).len() as f32 * CAPTION_LINE;
    let help_height: f32 = help.iter().map(|line| height(line, room)).sum();
    help_height + state.map_or(0.0, |state| height(state, room - STATE_INDENT))
}
