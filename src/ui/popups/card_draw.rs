//! A preview's cards: where each sits, and how it is drawn around its live
//! thumbnail. The thumbnail's rectangle is a hole Hexway never paints, since
//! DWM composes the thumbnail outside our drawing: the well's dark base is
//! laid as bands around it, so it reads as a frame whatever order DWM and our
//! content take. A card with no thumbnail (a window that asks not to be
//! captured, a minimized one DWM keeps no image of, one DWM cannot show)
//! shows its app's large icon instead.

// -- Crate Imports --
use super::cards::{
    CardLayout, card_box, card_thumbnail, cards_panel, close_of, new_window_box, title_row_of,
    well_of,
};
use super::flyout::{MARGIN, WindowFlyout};
use super::rows::FlyoutRow;
use super::thumbnail_holes::bands_outside;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::copy::TITLE_NOT_RESPONDING;
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::waits_for;
use crate::ui::start::{IconRequest, icon_key};

/// The fallback icon's side in a card's well.
const LARGE_ICON: f32 = 48.0;

impl WindowFlyout {
    /// Each row's box when the windows show as cards, in window DIPs.
    pub(super) fn card_boxes(&self, layout: CardLayout) -> Vec<(usize, LogicalRect)> {
        let widths = self.card_widths();
        let panel = cards_panel(&widths, layout, self.grown, self.has_new_window());
        let mut card = 0;
        self.rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let rect = match row {
                    FlyoutRow::Window { .. } => {
                        card += 1;
                        card_box(&widths, card - 1, layout, self.grown)
                    }
                    _ => new_window_box(&widths, layout, panel.width, self.grown),
                };
                (index, shifted(rect, MARGIN))
            })
            .collect()
    }

    /// The large icons cards fall back on, at the pixel size they draw at.
    pub(super) fn wanted_card_icons(&self, scale: DpiScale, wanted: &mut Vec<IconRequest>) {
        if self.cards.is_none() {
            return;
        }
        let pixels = scale.logical_to_physical(LARGE_ICON).max(1) as u32;
        for row in &self.rows {
            if let FlyoutRow::Window { icon: Some(of), .. } = row {
                let key = icon_key(of, pixels);
                if !wanted.iter().any(|request| request.key == key) {
                    wanted.push(IconRequest {
                        key,
                        of: of.clone(),
                        pixels,
                    });
                }
            }
        }
    }

    /// One card in its box.
    pub(super) fn draw_card(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        card: LogicalRect,
    ) -> Result<(), RenderError> {
        let FlyoutRow::Window {
            id,
            icon,
            active,
            initial,
            ..
        } = &self.rows[index]
        else {
            return Ok(());
        };
        if self.selected == Some(index) {
            let plate = match self.style {
                BarStyle::Premium => Shape::RoundedRect {
                    bounds: card,
                    radius: 8.0,
                },
                BarStyle::Console => Shape::Rect(card),
            };
            context.fill_shape(&plate, Fill::Solid(palette.surface_control))?;
        }
        let well = well_of(card);
        let ground = self.opaque_palette(palette).surface_base;
        let scale = context.dpi_scale();
        match self.source_of(*id) {
            Some(source) => {
                let hole = card_thumbnail(well, source, scale);
                for band in bands_outside(well, &[hole]) {
                    context.fill_rect(band, ground)?;
                }
            }
            None => {
                context.fill_rect(well, ground)?;
                let middle = (
                    (well.left + well.right) / 2.0,
                    (well.top + well.bottom) / 2.0,
                );
                let bounds = scale.snap_rect(LogicalRect {
                    left: middle.0 - LARGE_ICON / 2.0,
                    top: middle.1 - LARGE_ICON / 2.0,
                    right: middle.0 + LARGE_ICON / 2.0,
                    bottom: middle.1 + LARGE_ICON / 2.0,
                });
                if let Some(of) = icon {
                    let pixels = scale.logical_to_physical(LARGE_ICON).max(1) as u32;
                    let key = icon_key(of, pixels);
                    if !context.draw_image(key, bounds, 1.0)? && !waits_for(context, key, bounds) {
                        self.draw_initial(context, palette, *initial, bounds)?;
                    }
                }
            }
        }
        let well_shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds: well,
                radius: 4.0,
            },
            BarStyle::Console => Shape::Rect(well),
        };
        context.outline_shape(&well_shape, palette.stroke_subtle)?;
        if *active {
            let line = LogicalRect {
                left: card.left + 8.0,
                top: card.top,
                right: card.right - 8.0,
                bottom: card.top + 2.0,
            };
            context.fill_rect(line, palette.active_line)?;
        }
        self.draw_card_title(context, palette, index, card)?;
        self.draw_toolbar(context, palette, index, card)
    }

    /// A card's title row: the icon and its app's overlay, the title, the
    /// app's progress words under it, and the close button while the card is
    /// marked.
    fn draw_card_title(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        card: LogicalRect,
    ) -> Result<(), RenderError> {
        let FlyoutRow::Window {
            own_icon,
            icon,
            initial,
            title,
            hung,
            closable,
            ..
        } = &self.rows[index]
        else {
            return Ok(());
        };
        let row = title_row_of(card, self.grown);
        let icons = [own_icon.as_ref(), icon.as_ref()];
        self.draw_icon(context, palette, &icons, *initial, row, 16.0)?;
        self.draw_row_overlay(context, index, row, 16.0)?;
        let mut right = row.right - 8.0;
        if self.selected == Some(index) && *closable {
            let close = close_of(card);
            right = close.left - 8.0;
            let hovered = self.close_marked(index);
            if hovered {
                context.fill_shape(
                    &self.plate(close, 4.0),
                    Fill::Solid(palette.surface_pressed),
                )?;
            }
            let glyph_box = LogicalRect {
                left: close.left + 6.0,
                top: close.top + 6.0,
                right: close.right - 6.0,
                bottom: close.bottom - 6.0,
            };
            let color = if hovered {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            context.stroke_glyph(&CLOSE, glyph_box, color, self.finish())?;
        }
        let shown = if *hung {
            self.catalog.fill(TITLE_NOT_RESPONDING, [title])
        } else {
            title.clone()
        };
        let title_box = LogicalRect {
            left: row.left + 32.0,
            right: right.max(row.left + 32.0),
            ..row
        };
        context.draw_text(
            &shown,
            TextStyle::Body,
            self.card_title_line(title_box),
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        self.draw_card_words(context, palette, index, title_box)
    }
}

fn shifted(rect: LogicalRect, by: f32) -> LogicalRect {
    LogicalRect {
        left: rect.left + by,
        top: rect.top + by,
        right: rect.right + by,
        bottom: rect.bottom + by,
    }
}
