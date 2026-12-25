//! A colour's compact format line under its answer card: the format's label,
//! the value to copy, and the note that qualifies it (CMYK has no printer
//! profile) at the right. Selected like a row, copied with Enter. The
//! selected row's plate, which every row of Results shares, is drawn here.

// -- Crate Imports --
use super::results::ROW_INSET;
use crate::config::BarStyle;
use crate::locale::TextKey;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::draw_keycap;
use crate::ui::copy::KEY_ENTER;
use crate::ui::start::answers::Answer;
use crate::ui::start::geometry::SIDE_INSET;
use crate::ui::start::{Start, Target};

/// Where a line's label and its value start, from the column's left edge.
const LABEL_LEFT: f32 = 28.0;
const VALUE_LEFT: f32 = 84.0;

impl Start {
    /// The selected row's plate: a wash with the accent rail, or the
    /// console's pointed plate.
    pub(super) fn draw_row_selection(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: LogicalRect,
        target: Target,
    ) -> Result<(), RenderError> {
        let middle = (row.top + row.bottom) / 2.0;
        let wash = if self.pressed == Some(target) { palette.accent_wash_strong } else { palette.accent_wash };
        let plate = LogicalRect { left: row.left + ROW_INSET, right: row.right - ROW_INSET, ..row };
        match self.style {
            BarStyle::Premium => {
                let shape = Shape::RoundedRect { bounds: plate, radius: 6.0 };
                context.fill_shape(&shape, Fill::Solid(wash))?;
                let rail = LogicalRect { left: row.left + 12.0, top: middle - 8.0, right: row.left + 15.0, bottom: middle + 8.0 };
                context.fill_shape(&Shape::RoundedRect { bounds: rail, radius: 1.5 }, Fill::Solid(palette.accent))
            }
            BarStyle::Console => {
                let pointed = Shape::LeadingPoint { bounds: plate, point_depth: 12.0 };
                context.fill_shape(&pointed, Fill::Solid(wash))?;
                context.outline_shape(&pointed, palette.accent)
            }
        }
    }

    pub(super) fn draw_format_line(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        line: (&Answer, Option<TextKey>),
        row: LogicalRect,
        selected: bool,
        target: Target,
    ) -> Result<(), RenderError> {
        let palette = self.plate_palette(palette, selected);
        let (answer, note) = line;
        let middle = (row.top + row.bottom) / 2.0;
        let mut right = row.right - SIDE_INSET;
        if selected {
            self.draw_row_selection(context, palette, row, target)?;
            let enter = self.text(KEY_ENTER);
            right = draw_keycap(context, palette, self.style, enter, right, middle, true)?.left - 12.0;
        }
        let label = LogicalRect { left: row.left + LABEL_LEFT, right: row.left + VALUE_LEFT - 8.0, ..row };
        context.draw_text(&answer.echo, TextStyle::Label, label, palette.text_secondary, TextAlignment::Leading)?;
        if let Some(note) = note {
            let words = self.text(note);
            let width = context.measure_text(words, TextStyle::Caption).width.ceil();
            let bounds = LogicalRect { left: right - width - 1.0, right, ..row };
            context.draw_text(words, TextStyle::Caption, bounds, palette.text_tertiary, TextAlignment::Trailing)?;
            right = bounds.left - 12.0;
        }
        let value = LogicalRect { left: row.left + VALUE_LEFT, right, ..row };
        context.draw_text(&answer.value, TextStyle::Body, value, palette.text_primary, TextAlignment::Leading)
    }
}
