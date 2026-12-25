//! Drawing a window list surface in the Start and flyout look: the raised
//! panel with its shadow in an 8 DIP margin (a rounded gradient plate with a
//! glass lip, or a chamfered console plate with corner brackets), the app's
//! well under a jump list's rows (`jump_row_draw`), then its rows. The marked
//! row takes the control plate; the active window's row a
//! neutral rail; a marked window row its close button; a menu row that cannot
//! act says why under it; a confirming row its question and two buttons. The
//! window and app rows are drawn in `flyout_row_draw`, an action row in
//! `action_row_draw`, and cards in `card_draw`. A console panel's brackets take the accent once the surface
//! holds the focus, and only while no submenu beside it holds the keys.

// -- Crate Imports --
use super::flyout::{CLOSE_SIDE, FlyoutKind, MARGIN, WindowFlyout};
use super::rows::{FlyoutRow, ROW};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext,
    Shadow, Shape, TextAlignment, TextStyle,
};
use crate::ui::copy::NEW_WINDOW;
use crate::ui::glyphs::glyph_edit::PLUS;

impl WindowFlyout {
    pub(super) fn finish(&self) -> GlyphFinish {
        match self.style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        }
    }

    /// The close button of a window row's box.
    pub(super) fn close_box(row: LogicalRect) -> LogicalRect {
        let middle = (row.top + row.bottom) / 2.0;
        LogicalRect {
            left: row.right - 6.0 - CLOSE_SIDE,
            top: middle - CLOSE_SIDE / 2.0,
            right: row.right - 6.0,
            bottom: middle + CLOSE_SIDE / 2.0,
        }
    }

    pub(super) fn plate(&self, bounds: LogicalRect, radius: f32) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius },
            BarStyle::Console => Shape::Chamfer {
                bounds,
                cut: (radius / 3.0).round().max(2.0),
            },
        }
    }

    /// The panel in its window, past the room for its shadow.
    pub(super) fn panel_rect(&self) -> LogicalRect {
        let size = self.panel_size();
        LogicalRect { left: MARGIN, top: MARGIN, right: MARGIN + size.width, bottom: MARGIN + size.height }
    }

    /// A round panel's corner.
    pub(super) fn panel_radius(&self) -> f32 {
        if self.kind == FlyoutKind::Tip { 8.0 } else { 12.0 }
    }

    /// Draw the surface into a window of `size()`.
    pub fn draw(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let tip = self.kind == FlyoutKind::Tip;
        let panel = self.panel_rect();
        let shape = match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds: panel,
                radius: self.panel_radius(),
            },
            BarStyle::Console => Shape::Chamfer {
                bounds: panel,
                cut: if tip { 4.0 } else { 12.0 },
            },
        };
        context.draw_shadow(
            &[shape],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 2.0 },
                blur: 8.0,
                color: palette.shadow_key,
            },
        )?;
        match (self.style, self.glass.as_deref()) {
            (BarStyle::Premium, Some(glass)) => self.draw_glass_ground(context, &shape, glass)?,
            (BarStyle::Premium, None) => {
                context.fill_shape(
                    &shape,
                    Fill::VerticalGradient {
                        top: palette.raised_top,
                        bottom: palette.raised_bottom,
                    },
                )?;
                context.outline_shape(&shape, palette.stroke_subtle)?;
                let pixel = context.dpi_scale().device_pixel();
                let lip = LogicalRect {
                    left: panel.left + 12.0,
                    top: panel.top + pixel,
                    right: panel.right - 12.0,
                    bottom: panel.top + pixel * 2.0,
                };
                context.fill_rect(lip, palette.glass_lip)?;
            }
            (BarStyle::Console, _) => {
                context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
                context.outline_shape(&shape, palette.stroke_strong)?;
                // Only the panel holding the keys: a submenu while one is open.
                let brackets = if self.is_held() && self.child.is_none() {
                    palette.accent.with_alpha(0.7)
                } else {
                    palette.stroke_strong
                };
                self.draw_brackets(context, panel, brackets)?;
            }
        }
        if let Some(well) = self.well_rect(panel) {
            self.draw_jump_well(context, palette, well)?;
        }
        for (index, bounds) in self.boxes() {
            self.draw_row(context, palette, index, bounds)?;
        }
        Ok(())
    }

    /// The console's corner brackets, 8 by 8, inset 4.
    fn draw_brackets(
        &self,
        context: &mut RenderContext<'_>,
        panel: LogicalRect,
        color: Color,
    ) -> Result<(), RenderError> {
        let pixel = context.dpi_scale().device_pixel();
        let (inset, arm) = (4.0, 8.0);
        let (left, top) = (panel.left + inset, panel.top + inset);
        let (right, bottom) = (panel.right - inset, panel.bottom - inset);
        let arms = [
            (left, top, left + arm, top + pixel),
            (left, top, left + pixel, top + arm),
            (right - arm, bottom - pixel, right, bottom),
            (right - pixel, bottom - arm, right, bottom),
        ];
        for (left, top, right, bottom) in arms {
            context.fill_rect(
                LogicalRect {
                    left,
                    top,
                    right,
                    bottom,
                },
                color,
            )?;
        }
        Ok(())
    }

    fn draw_row(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        index: usize,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let head = LogicalRect {
            bottom: bounds.top + ROW.min(bounds.height()),
            ..bounds
        };
        let marked = self.selected == Some(index);
        let pixel = context.dpi_scale().device_pixel();
        let row = &self.rows[index];
        if let FlyoutRow::NewWindow { .. }
        | FlyoutRow::Action {
            separated: true, ..
        } = row
        {
            let line = LogicalRect {
                top: bounds.top - 4.0,
                bottom: bounds.top - 4.0 + pixel,
                ..bounds
            };
            if !matches!(row, FlyoutRow::Action { .. }) || index > 0 {
                context.fill_rect(line, palette.stroke_subtle)?;
            }
        }
        let card = self.cards.is_some() && matches!(row, FlyoutRow::Window { .. });
        if marked && row.is_selectable() && !card && !self.own_plate_takes_mark(index) {
            context.fill_shape(&self.plate(head, 6.0), Fill::Solid(palette.surface_control))?;
        }
        let middle = (head.top + head.bottom) / 2.0;
        let palette = self.row_palette(palette, index);
        match row {
            FlyoutRow::Tip { text } => context.draw_text(
                text,
                TextStyle::Caption,
                bounds,
                palette.text_primary,
                TextAlignment::Center,
            ),
            FlyoutRow::Window { .. } if self.cards.is_some() => {
                self.draw_card(context, palette, index, bounds)
            }
            FlyoutRow::Window { .. } => self.draw_window_row(context, palette, index, head),
            FlyoutRow::Heading { .. }
            | FlyoutRow::Name(_)
            | FlyoutRow::Check { .. }
            | FlyoutRow::Swatches { .. }
            | FlyoutRow::Mode { .. }
            | FlyoutRow::Note { .. }
            | FlyoutRow::Member { .. } => self
                .draw_form_row(context, palette, index, bounds)
                .map(|_| ()),
            FlyoutRow::JumpHeader { name, icon } => {
                self.draw_jump_header(context, palette, (name, icon.as_ref()), bounds)
            }
            FlyoutRow::Category { text } => self.draw_category(context, palette, text, bounds),
            FlyoutRow::Section { count, open, .. } => {
                self.draw_section(context, palette, (*count, *open), bounds)
            }
            FlyoutRow::Miniature(miniature) => super::card_miniature::draw_miniature(
                context,
                (self.opaque_palette(palette), self.style),
                bounds,
                miniature,
                &self.zone_thumbnails(context.dpi_scale()),
            ),
            FlyoutRow::App { .. } => self.draw_app_row(context, palette, (index, head), row),
            FlyoutRow::NewWindow { .. } => {
                let color = if marked {
                    palette.text_primary
                } else {
                    palette.text_secondary
                };
                let glyph_box = LogicalRect {
                    left: head.left + 8.0,
                    top: middle - 8.0,
                    right: head.left + 24.0,
                    bottom: middle + 8.0,
                };
                context.stroke_glyph(&PLUS, glyph_box, color, self.finish())?;
                let label = LogicalRect {
                    left: head.left + 32.0,
                    ..head
                };
                context.draw_text(
                    self.catalog.text(NEW_WINDOW),
                    TextStyle::Body,
                    label,
                    color,
                    TextAlignment::Leading,
                )
            }
            FlyoutRow::Action { action, label, note, access, .. } => {
                self.draw_jump_icon(context, index, head)?;
                self.draw_action_row(
                    context,
                    palette,
                    index,
                    (head, bounds),
                    (label, *access, action.opens_submenu()),
                    note.is_some(),
                )
            }
        }
    }
}
