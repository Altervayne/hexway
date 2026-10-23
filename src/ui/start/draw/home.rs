//! Home's chrome: the band of quick actions (each label at most 160 DIP, and
//! a "+N" chip for the ones with no room), the page header with its corridor
//! hairline, and the footer (the person, the page indicator, settings and
//! power). Hover is a compositor veil; what these draw is rest, pressed, held
//! and focus.

// -- Crate Imports --
use super::panel_shape::fill_panel_part;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::fit_value;
use crate::ui::glyphs::{draw_listed_glyph, glyph_set};
use crate::ui::start::geometry::{CHIP_HEIGHT, CHIP_TOP, SIDE_INSET, StartGeometry};
use crate::ui::start::{Start, Target};

pub(super) const CHIP_GAP: f32 = 8.0;
const BUTTON_SIZE: f32 = 32.0;
/// The widest a chip's label is drawn: a longer one is trimmed.
pub(super) const LABEL_CAP: f32 = 160.0;

/// A chip's width for content `wanted` wide, rounded up to 4.
pub(super) fn chip_width(wanted: f32) -> f32 {
    (wanted / 4.0).ceil() * 4.0
}

impl Start {
    pub(super) fn draw_band(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let style = match self.style {
            BarStyle::Premium => TextStyle::Caption,
            BarStyle::Console => TextStyle::Label,
        };
        let extra = self.chip_extra();
        let (chips, shown, more) = {
            let measure = |text: &str| context.measure_text(text, style).width;
            let chips: Vec<_> = self
                .band_chips()
                .into_iter()
                .map(|chip| {
                    let label = self.styled(&chip.label);
                    let text = fit_value(&label, LABEL_CAP, str::to_owned, measure);
                    let width = chip_width(30.0 + measure(&text) + 12.0) + extra;
                    (chip, text, width)
                })
                .collect();
            let room = self.size.width - SIDE_INSET * 2.0 - self.band_add_room();
            let more = |hidden: usize| {
                let text = format!("+{hidden}");
                let width = chip_width(12.0 + measure(&text) + 12.0);
                (text, width)
            };
            let total: f32 = chips.iter().map(|(_, _, width)| width + CHIP_GAP).sum();
            let mut shown = chips.len();
            if total - CHIP_GAP > room {
                let mut used = 0.0;
                shown = 0;
                for (index, (_, _, width)) in chips.iter().enumerate() {
                    used += width + CHIP_GAP;
                    if used + more(chips.len() - index - 1).1 > room {
                        break;
                    }
                    shown = index + 1;
                }
            }
            let more = (shown < chips.len()).then(|| more(chips.len() - shown));
            (chips, shown, more)
        };
        self.runs.band_shown = Some(shown);
        let mut left = SIDE_INSET;
        for (index, (chip, text, width)) in chips.into_iter().take(shown).enumerate() {
            let bounds = LogicalRect {
                left,
                top: CHIP_TOP,
                right: left + width,
                bottom: CHIP_TOP + CHIP_HEIGHT,
            };
            let target = Target::Chip(index);
            self.control_plate(
                context,
                palette,
                target,
                bounds,
                Some(palette.plate_rest),
                false,
            )?;
            let glyph_box = LogicalRect {
                left: left + 8.0,
                top: CHIP_TOP + 8.0,
                right: left + 24.0,
                bottom: CHIP_TOP + 24.0,
            };
            let (glyph_ink, label_ink) = match chip.off {
                true => (palette.text_disabled, palette.text_disabled),
                false => (palette.text_secondary, palette.text_primary),
            };
            draw_listed_glyph(context, chip.glyph, glyph_box, glyph_ink, self.finish())?;
            let text_bounds = LogicalRect {
                left: left + 30.0,
                right: bounds.right - extra,
                ..bounds
            };
            context.draw_text(&text, style, text_bounds, label_ink, TextAlignment::Leading)?;
            self.hits.push((bounds, target));
            if extra > 0.0 {
                self.draw_chip_remove(context, palette, bounds, index)?;
            }
            left = bounds.right + CHIP_GAP;
        }
        // The overflow chip belongs to the chips, so the "+" chip ends the row.
        if let Some((text, width)) = more {
            let bounds = LogicalRect {
                left,
                top: CHIP_TOP,
                right: left + width,
                bottom: CHIP_TOP + CHIP_HEIGHT,
            };
            let target = Target::ChipMore;
            self.control_plate(
                context,
                palette,
                target,
                bounds,
                Some(palette.plate_rest),
                false,
            )?;
            context.draw_text(
                &text,
                style,
                bounds,
                palette.text_primary,
                TextAlignment::Center,
            )?;
            self.hits.push((bounds, target));
            left = bounds.right + CHIP_GAP;
        }
        if self.arrange.editing {
            self.draw_band_add(context, palette, left)?;
        }
        Ok(())
    }

    pub(super) fn draw_footer(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: StartGeometry,
    ) -> Result<(), RenderError> {
        let footer = geometry.footer;
        fill_panel_part(
            context,
            self.style,
            self.flush_edge,
            geometry.panel,
            footer,
            palette.surface_base,
        )?;
        let pixel = context.dpi_scale().device_pixel();
        context.fill_rect(
            LogicalRect {
                bottom: footer.top + pixel,
                ..footer
            },
            palette.stroke_subtle,
        )?;
        let middle = (footer.top + footer.bottom) / 2.0;
        if self.arrange.footer.is_some() || self.picks_shown() {
            self.draw_footer_line(context, palette, footer)?;
        } else if self.arrange.save_failed {
            self.draw_save_failure(context, palette, footer)?;
        } else {
            self.draw_person(context, palette, footer)?;
            self.draw_page_indicator(context, palette, footer)?;
        }

        // Settings and power.
        let power = LogicalRect {
            left: footer.right - SIDE_INSET - BUTTON_SIZE,
            top: middle - BUTTON_SIZE / 2.0,
            right: footer.right - SIDE_INSET,
            bottom: middle + BUTTON_SIZE / 2.0,
        };
        let gear = LogicalRect {
            left: power.left - 8.0 - BUTTON_SIZE,
            right: power.left - 8.0,
            ..power
        };
        let settings_glyph = match self.style {
            BarStyle::Premium => &glyph_set::SETTINGS,
            BarStyle::Console => &glyph_set::SETTINGS_CONSOLE,
        };
        for (bounds, target, glyph, held) in [
            (gear, Target::Gear, settings_glyph, false),
            (
                power,
                Target::Power,
                &glyph_set::POWER,
                self.power_menu_open,
            ),
        ] {
            self.control_plate(context, palette, target, bounds, None, held)?;
            let glyph_box = LogicalRect {
                left: bounds.left + 6.0,
                top: bounds.top + 6.0,
                right: bounds.right - 6.0,
                bottom: bounds.bottom - 6.0,
            };
            context.stroke_glyph(glyph, glyph_box, palette.text_secondary, self.finish())?;
            self.hits.push((bounds, target));
        }
        Ok(())
    }
}
