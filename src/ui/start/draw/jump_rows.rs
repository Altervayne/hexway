//! An app's jump list well in Start's menus, painted by Start's own menu
//! painter: a recessed plate of the base surface under the app's rows,
//! Start's own rows left on the menu's plate; the header with the app's icon
//! in the glyph's place and its name as the app writes it; a heading in the
//! lower 20 DIPs of its row, in the secondary text colour and never the
//! accent, Console's in its capitals; and an item's own icon in the glyph's
//! place once decoded, an empty slot until then, never the app's in its
//! place.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{DpiScale, Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::console_upper;
use crate::ui::start::edit::{MenuRow, WellRow};
use crate::ui::start::{IconOf, IconRequest, Start, icon_key};

/// The icon in a row's glyph place: its side and its inset.
const ICON_SIDE: f32 = 16.0;
const ICON_INSET: f32 = 12.0;
/// A row's label inset, after the glyph place, and a heading's.
const LABEL_INSET: f32 = 40.0;
const CAPTION_INSET: f32 = 12.0;
/// The height a heading's words sit in at its row's foot.
const CAPTION_TEXT: f32 = 20.0;
/// The well's corner.
const WELL_RADIUS: f32 = 8.0;

impl Start {
    /// Draw the well `bounds`, under its rows.
    pub(super) fn draw_jump_well(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let shape = self.plate_shape(bounds, WELL_RADIUS);
        context.fill_shape(&shape, Fill::Solid(palette.surface_base))?;
        context.outline_shape(&shape, palette.stroke_subtle)
    }

    /// Draw `row` in `bounds` when it is a well's header or heading, which
    /// draw nothing else. Returns whether it was one.
    pub(super) fn draw_well_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &MenuRow,
        bounds: LogicalRect,
    ) -> Result<bool, RenderError> {
        match &row.well {
            Some(WellRow::Header(icon)) => {
                if let Some(of) = icon {
                    draw_glyph_place_icon(context, of, bounds)?;
                }
                let words = LogicalRect { left: bounds.left + LABEL_INSET, right: bounds.right - 8.0, ..bounds };
                context.draw_text(&row.label, TextStyle::Body, words, palette.text_primary, TextAlignment::Leading)?;
                Ok(true)
            }
            Some(WellRow::Caption) => {
                let words = LogicalRect { left: bounds.left + CAPTION_INSET, top: bounds.bottom - CAPTION_TEXT, ..bounds };
                let (text, style) = match self.style {
                    BarStyle::Console => (console_upper(&row.label), TextStyle::Label),
                    BarStyle::Premium => (row.label.clone(), TextStyle::CaptionStrong),
                };
                context.draw_text(&text, style, words, palette.text_secondary, TextAlignment::Leading)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Draw a well item's own icon in the glyph place of its row `head`.
    pub(super) fn draw_well_icon(
        &self,
        context: &mut RenderContext<'_>,
        row: &MenuRow,
        head: LogicalRect,
    ) -> Result<(), RenderError> {
        match &row.well {
            Some(WellRow::Item { icon: Some(of), .. }) => draw_glyph_place_icon(context, of, head),
            _ => Ok(()),
        }
    }
}

/// The icons the rows of the open menu and its cascade want at `scale`: a
/// well's header and its items', 16 DIP.
pub(in crate::ui::start) fn wanted_well_icons(rows: &[&[MenuRow]], scale: DpiScale, wanted: &mut Vec<IconRequest>) {
    let pixels = scale.logical_to_physical(ICON_SIDE).max(1) as u32;
    let icons = rows.iter().flat_map(|rows| rows.iter()).filter_map(|row| match &row.well {
        Some(WellRow::Header(icon) | WellRow::Item { icon, .. }) => icon.as_ref(),
        _ => None,
    });
    for of in icons {
        let key = icon_key(of, pixels);
        if !wanted.iter().any(|request| request.key == key) {
            wanted.push(IconRequest { key, of: of.clone(), pixels });
        }
    }
}

/// Draw `of` 16 DIP square, one pixel to one pixel, in the glyph place of
/// the row `head`, when the device holds it; else nothing.
fn draw_glyph_place_icon(context: &mut RenderContext<'_>, of: &IconOf, head: LogicalRect) -> Result<(), RenderError> {
    let middle = (head.top + head.bottom) / 2.0;
    let pixels = context.dpi_scale().logical_to_physical(ICON_SIDE).max(1) as u32;
    let at = LogicalRect {
        left: head.left + ICON_INSET,
        top: middle - ICON_SIDE / 2.0,
        right: head.left + ICON_INSET + ICON_SIDE,
        bottom: middle + ICON_SIDE / 2.0,
    };
    context.draw_image(icon_key(of, pixels), at, 1.0).map(|_| ())
}
