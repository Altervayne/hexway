//! The power menu, painted into the menu layer above the power button: Sign
//! out, Restart and Shut down, each a 40 row. A choice expands in place into
//! its confirm: the question, then the destructive button and Cancel, which
//! arm after a moment. Sleep is absent rather than a dead row.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_set;
use crate::ui::start::activation::POWER_ROWS;
use crate::ui::start::confirm::ConfirmPlace;
use crate::ui::start::geometry::{SIDE_INSET, StartGeometry};
use crate::ui::start::{Start, Target};

const MENU_WIDTH: f32 = 232.0;
const PADDING: f32 = 4.0;
const ROW: f32 = 40.0;
const CONFIRM_EXTRA: f32 = 64.0;
/// Room around the menu in its layer for its shadow.
pub(in crate::ui::start) const MENU_MARGIN: f32 = 16.0;

impl Start {
    /// The menu's plate, above the power button.
    pub(in crate::ui::start) fn power_menu_bounds(&self) -> LogicalRect {
        let footer = StartGeometry::of(self.size).footer;
        let confirming = matches!(&self.confirm, Some(confirm) if matches!(confirm.place, ConfirmPlace::Menu(_)));
        let height = PADDING * 2.0
            + ROW * POWER_ROWS.len() as f32
            + if confirming { CONFIRM_EXTRA } else { 0.0 };
        let right = footer.right - SIDE_INSET;
        LogicalRect {
            left: right - MENU_WIDTH,
            top: footer.top - 8.0 - height,
            right,
            bottom: footer.top - 8.0,
        }
    }

    /// Each row's place, and the confirm's below its row.
    fn power_menu_rows(&self) -> Vec<LogicalRect> {
        let plate = self.power_menu_bounds();
        let confirm_row = match &self.confirm {
            Some(confirm) => match confirm.place {
                ConfirmPlace::Menu(row) => Some(row),
                ConfirmPlace::Row(_) | ConfirmPlace::Context(_) => None,
            },
            None => None,
        };
        let mut top = plate.top + PADDING;
        (0..POWER_ROWS.len())
            .map(|index| {
                let row = LogicalRect {
                    left: plate.left + PADDING,
                    top,
                    right: plate.right - PADDING,
                    bottom: top + ROW,
                };
                top += ROW
                    + if confirm_row == Some(index) {
                        CONFIRM_EXTRA
                    } else {
                        0.0
                    };
                row
            })
            .collect()
    }

    /// The menu's places for the pointer, above everything under it.
    pub(in crate::ui::start) fn record_power_menu_hits(&mut self) {
        let plate = self.power_menu_bounds();
        self.hits.push((plate, Target::MenuRow(usize::MAX)));
        let rows = self.power_menu_rows();
        for (index, row) in rows.into_iter().enumerate() {
            self.hits.push((row, Target::MenuRow(index)));
            if matches!(&self.confirm, Some(confirm) if confirm.place == ConfirmPlace::Menu(index))
            {
                let (accept, cancel) = confirm_buttons(row);
                self.hits.push((accept, Target::ConfirmYes));
                self.hits.push((cancel, Target::ConfirmNo));
            }
        }
    }

    pub(super) fn draw_power_menu(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let plate = self.power_menu_bounds();
        let shape = self.plate_shape(plate, 8.0);
        context.draw_shadow(
            &[shape],
            Shadow {
                offset: LogicalPoint { x: 0.0, y: 4.0 },
                blur: 12.0,
                color: palette.shadow_key,
            },
        )?;
        context.fill_shape(&shape, Fill::Solid(palette.surface_raised))?;
        let frame = if self.style == BarStyle::Console {
            palette.stroke_strong
        } else {
            palette.stroke_subtle
        };
        context.outline_shape(&shape, frame)?;
        let glyphs = [&glyph_set::SIGN_OUT, &glyph_set::RESTART, &glyph_set::POWER];
        for (index, row) in self.power_menu_rows().into_iter().enumerate() {
            let target = Target::MenuRow(index);
            let selected = self.focus == Some(target) || self.hover == Some(target);
            let middle = (row.top + row.bottom) / 2.0;
            if selected {
                let wash = if self.pressed == Some(target) {
                    palette.accent_wash_strong
                } else {
                    palette.accent_wash
                };
                context.fill_shape(&self.plate_shape(row, 6.0), Fill::Solid(wash))?;
                let rail = LogicalRect {
                    left: row.left + 4.0,
                    top: middle - 8.0,
                    right: row.left + 7.0,
                    bottom: middle + 8.0,
                };
                context.fill_shape(
                    &Shape::RoundedRect {
                        bounds: rail,
                        radius: 1.5,
                    },
                    Fill::Solid(palette.accent),
                )?;
            }
            let glyph_box = LogicalRect {
                left: row.left + 12.0,
                top: middle - 8.0,
                right: row.left + 28.0,
                bottom: middle + 8.0,
            };
            context.stroke_glyph(
                glyphs[index],
                glyph_box,
                palette.text_secondary,
                self.finish(),
            )?;
            let label = LogicalRect {
                left: row.left + 40.0,
                ..row
            };
            context.draw_text(
                POWER_ROWS[index].0,
                TextStyle::Body,
                label,
                palette.text_primary,
                TextAlignment::Leading,
            )?;
            if let Some(confirm) = &self.confirm {
                if confirm.place == ConfirmPlace::Menu(index) {
                    let question = LogicalRect {
                        left: row.left + 12.0,
                        top: row.bottom + 2.0,
                        right: row.right - 8.0,
                        bottom: row.bottom + 22.0,
                    };
                    context.draw_text(
                        &confirm.question,
                        TextStyle::CaptionStrong,
                        question,
                        palette.text_primary,
                        TextAlignment::Leading,
                    )?;
                    let armed = confirm.is_armed(Instant::now());
                    let critical = if armed {
                        palette.status_critical
                    } else {
                        palette.status_critical.with_alpha(0.5)
                    };
                    let (accept, cancel) = confirm_buttons(row);
                    context.outline_shape(&self.plate_shape(accept, 6.0), critical)?;
                    let accept_text = format!("Enter: {}", confirm.verb);
                    context.draw_text(
                        &accept_text,
                        TextStyle::Caption,
                        accept,
                        critical,
                        TextAlignment::Center,
                    )?;
                    context.fill_shape(
                        &self.plate_shape(cancel, 6.0),
                        Fill::Solid(palette.surface_control),
                    )?;
                    context.draw_text(
                        "Esc: Cancel",
                        TextStyle::Caption,
                        cancel,
                        palette.text_primary,
                        TextAlignment::Center,
                    )?;
                }
            }
        }
        Ok(())
    }
}

/// The confirm's two buttons under `row`.
fn confirm_buttons(row: LogicalRect) -> (LogicalRect, LogicalRect) {
    let top = row.bottom + 26.0;
    let accept = LogicalRect {
        left: row.left + 8.0,
        top,
        right: row.left + 128.0,
        bottom: top + 28.0,
    };
    let cancel = LogicalRect {
        left: accept.right + 8.0,
        right: row.right - 8.0,
        ..accept
    };
    (accept, cancel)
}
