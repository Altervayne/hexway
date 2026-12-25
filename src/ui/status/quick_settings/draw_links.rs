//! Drawing the quick settings panel's rows that open Windows' own pages
//! where Hexway cannot set the state itself: energy saver (with a battery)
//! and the power mode, each with its value, then Airplane mode, Do not
//! disturb and Night light; each says "Opens Settings" in full and never
//! looks like a toggle. And the footer's battery: its glyph, its percent and
//! what Windows says it is doing.

// -- Crate Imports --
use super::geometry::Geometry;
use super::{QuickSettingsPanel, Target};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Glyph, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{centred_box, draw_settings_link};
use crate::ui::copy::{
    LINK_AIRPLANE, LINK_DO_NOT_DISTURB, LINK_ENERGY_SAVER, LINK_NIGHT_LIGHT, LINK_POWER_MODE, OPENS_SETTINGS,
    POWER_MODE_BALANCED, POWER_MODE_EFFICIENCY, POWER_MODE_PERFORMANCE, RADIO_OFF, RADIO_ON, battery_percent,
    battery_state,
};
use crate::ui::glyphs::battery_glyph::draw_battery;
use crate::ui::glyphs::glyph_tools::PULSE;
use crate::ui::glyphs::link_glyphs::{CONSOLE_DO_NOT_DISTURB, DO_NOT_DISTURB, ENERGY_SAVER, NIGHT_LIGHT};
use crate::ui::glyphs::network_glyphs::AIRPLANE;
use crate::ui::status::connection_view::PowerModeShown;

/// A rect moved by `origin`.
pub(super) fn shifted(rect: LogicalRect, origin: LogicalPoint) -> LogicalRect {
    LogicalRect {
        left: rect.left + origin.x,
        top: rect.top + origin.y,
        right: rect.right + origin.x,
        bottom: rect.bottom + origin.y,
    }
}

impl QuickSettingsPanel {
    /// Energy saver with its state, and the power mode with its place.
    pub(super) fn draw_power_rows(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let power = self.feed.power;
        if let Some(row) = geometry.energy_saver.map(|row| shifted(row, origin)) {
            let value = self.catalog.text(if power.energy_saver { RADIO_ON } else { RADIO_OFF });
            let words = (self.catalog.text(LINK_ENERGY_SAVER), Some(value));
            self.draw_link(context, palette, (Target::EnergySaver, row), (&ENERGY_SAVER, 20.0), words)?;
        }
        let mode = power.mode.map(|mode| {
            self.catalog.text(match mode {
                PowerModeShown::BestEfficiency => POWER_MODE_EFFICIENCY,
                PowerModeShown::Balanced => POWER_MODE_BALANCED,
                PowerModeShown::BestPerformance => POWER_MODE_PERFORMANCE,
            })
        });
        let row = shifted(geometry.power_mode, origin);
        let words = (self.catalog.text(LINK_POWER_MODE), mode);
        self.draw_link(context, palette, (Target::PowerMode, row), (&PULSE, 20.0), words)
    }

    /// Airplane mode, Do not disturb and Night light.
    pub(super) fn draw_link_rows(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let do_not_disturb = match self.style {
            BarStyle::Premium => &DO_NOT_DISTURB,
            BarStyle::Console => &CONSOLE_DO_NOT_DISTURB,
        };
        let rows = [(&AIRPLANE, LINK_AIRPLANE), (do_not_disturb, LINK_DO_NOT_DISTURB), (&NIGHT_LIGHT, LINK_NIGHT_LIGHT)];
        for (index, ((glyph, label), row)) in rows.into_iter().zip(geometry.links).enumerate() {
            let row = shifted(row, origin);
            self.draw_link(context, palette, (Target::Link(index), row), (glyph, 16.0), (self.catalog.text(label), None))?;
        }
        Ok(())
    }

    /// One row that opens Windows' page: its glyph, its words, its note.
    fn draw_link(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (target, row): (Target, LogicalRect),
        (glyph, side): (&Glyph, f32),
        (label, value): (&str, Option<&str>),
    ) -> Result<(), RenderError> {
        let note = self.catalog.text(OPENS_SETTINGS);
        let look = self.look(target, false);
        let palette = self.frame.plate_palette(palette, look.lit());
        draw_settings_link(context, (palette, self.style), row, (label, value, note), look)?;
        let glyph_box = LogicalRect {
            left: row.left + 8.0,
            right: row.left + 8.0 + side,
            ..centred_box(row, side)
        };
        let ink = if value.is_some() { palette.text_primary } else { palette.text_secondary };
        context.stroke_glyph(glyph, glyph_box, ink, self.finish())?;
        self.focus_ring(context, palette, target, row)
    }

    /// The footer's battery: its glyph, its percent, and what it is doing.
    pub(super) fn draw_footer_battery(&self, context: &mut RenderContext<'_>, palette: &Palette, footer: LogicalRect) -> Result<(), RenderError> {
        let Some(battery) = self.feed.power.battery else {
            return Ok(());
        };
        let glyph = LogicalRect {
            left: footer.left + 16.0,
            right: footer.left + 36.0,
            ..centred_box(footer, 20.0)
        };
        draw_battery(context, glyph, &battery, palette.text_primary, palette, self.finish())?;
        let percent = battery_percent(&battery, self.catalog);
        let percent_box = LogicalRect {
            left: footer.left + 44.0,
            right: footer.left + 300.0,
            ..centred_box(footer, 20.0)
        };
        context.draw_text(&percent, TextStyle::BarValue, percent_box, palette.text_primary, TextAlignment::Leading)?;
        let Some(state) = battery_state(&battery, self.catalog) else {
            return Ok(());
        };
        let width = context.measure_text(&percent, TextStyle::BarValue).width.ceil();
        let state_box = LogicalRect {
            left: percent_box.left + width + 8.0,
            top: percent_box.top + 2.0,
            bottom: percent_box.bottom,
            ..percent_box
        };
        context.draw_text(&state, TextStyle::Caption, state_box, palette.text_secondary, TextAlignment::Leading)
    }
}
