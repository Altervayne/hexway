//! The power menu, painted into the menu layer up from the power button on
//! the side panel's foot: Sleep, Hibernate where Windows offers it, Restart
//! and Shut down, each a 40 row, a row that is off 56 with its reason under
//! it. Restart and Shut down expand in place into their confirm: the
//! question, then the destructive button and Cancel, which arm after a
//! moment. A selected row that is off takes a neutral plate, never the
//! accent's.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::start::account::account_words::off_note;
use crate::ui::start::confirm::ConfirmPlace;
use crate::ui::start::side_panel::POWER_LEFT;
use crate::ui::start::{Start, Target};

const PADDING: f32 = 4.0;
const ROW: f32 = 40.0;
const NOTED_ROW: f32 = 56.0;
const CONFIRM_EXTRA: f32 = 64.0;
/// Room around the menu in its layer for its shadow.
pub(in crate::ui::start) const MENU_MARGIN: f32 = 16.0;

impl Start {
    /// The menu's plate, up from the power button on the side panel's foot,
    /// kept inside the frame.
    pub(in crate::ui::start) fn power_menu_bounds(&self) -> LogicalRect {
        let geometry = self.geometry();
        let foot = self.side_layout().foot_top;
        let confirming = matches!(&self.confirm, Some(confirm) if matches!(confirm.place, ConfirmPlace::Menu(_)));
        let fit = &self.arrange.menu_fit;
        let rows: f32 = self.power_rows().iter().map(|row| if row.off.is_some() { NOTED_ROW } else { ROW }).sum();
        let height = PADDING * 2.0
            + rows
            + if confirming {
                CONFIRM_EXTRA + fit.stacked_extra()
            } else {
                0.0
            };
        let left = (geometry.side.left + POWER_LEFT).min(geometry.frame.right - MENU_MARGIN - fit.power_width);
        LogicalRect {
            left,
            top: (foot - 8.0 - height).max(MENU_MARGIN),
            right: left + fit.power_width,
            bottom: foot - 8.0,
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
        self.power_rows()
            .iter()
            .enumerate()
            .map(|(index, power)| {
                let height = if power.off.is_some() { NOTED_ROW } else { ROW };
                let row = LogicalRect {
                    left: plate.left + PADDING,
                    top,
                    right: plate.right - PADDING,
                    bottom: top + height,
                };
                top += height
                    + if confirm_row == Some(index) {
                        CONFIRM_EXTRA + self.arrange.menu_fit.stacked_extra()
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
                let (accept, cancel) = self.power_confirm_buttons(row);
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
        let powers = self.power_rows();
        for (index, row) in self.power_menu_rows().into_iter().enumerate() {
            let power = powers[index];
            let target = Target::MenuRow(index);
            let selected = self.focus == Some(target) || self.hover == Some(target);
            let middle = row.top + ROW / 2.0;
            if selected && power.off.is_some() {
                context.fill_shape(&self.plate_shape(row, 6.0), Fill::Solid(palette.surface_control))?;
                let center = (row.top + row.bottom) / 2.0;
                let rail = LogicalRect {
                    left: row.left + 4.0,
                    top: center - 8.0,
                    right: row.left + 7.0,
                    bottom: center + 8.0,
                };
                context.fill_shape(&Shape::RoundedRect { bounds: rail, radius: 1.5 }, Fill::Solid(palette.text_tertiary))?;
            } else if selected {
                let row = LogicalRect { bottom: row.top + ROW, ..row };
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
            let (glyph_ink, label_ink) = match power.off {
                Some(_) => (palette.text_disabled, palette.text_disabled),
                None => (palette.text_secondary, palette.text_primary),
            };
            context.stroke_glyph(power.glyph, glyph_box, glyph_ink, self.finish())?;
            let label = LogicalRect {
                left: row.left + 40.0,
                bottom: row.top + ROW,
                ..row
            };
            context.draw_text(self.text(power.verb), TextStyle::Body, label, label_ink, TextAlignment::Leading)?;
            if let Some(reason) = power.off {
                let note = LogicalRect {
                    left: row.left + 40.0,
                    top: row.top + ROW - 4.0,
                    right: row.right - 8.0,
                    bottom: row.top + ROW + 14.0,
                };
                let words = self.text(off_note(reason));
                context.draw_text(words, TextStyle::Caption, note, palette.text_tertiary, TextAlignment::Leading)?;
            }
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
                    let (accept, cancel) = self.power_confirm_buttons(row);
                    context.outline_shape(&self.plate_shape(accept, 6.0), critical)?;
                    let fit = &self.arrange.menu_fit;
                    context.draw_text(
                        &fit.accept.0,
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
                        &fit.cancel.0,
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

impl Start {
    /// The confirm's two buttons under `row`.
    fn power_confirm_buttons(&self, row: LogicalRect) -> (LogicalRect, LogicalRect) {
        self.arrange
            .menu_fit
            .buttons(row.left + 8.0, row.bottom + 26.0)
    }
}
