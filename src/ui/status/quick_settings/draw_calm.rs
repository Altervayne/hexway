//! Drawing the quick settings panel's Quiet mode and Focus tiles: Hexway's
//! own switches, so they look like the radios' toggles. Each says its own
//! state under its name: Quiet mode until when, or while presenting; Focus's
//! minutes left; off.

// -- Crate Imports --
use super::geometry::Geometry;
use super::{QuickSettingsPanel, Target};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, RenderContext};
use crate::ui::controls::{TileLook, draw_toggle_tile};
use crate::ui::copy::{CALM_FOCUS_LEFT, CALM_PRESENTING, CALM_UNTIL, CALM_UNTIL_OFF, FOCUS, QUIET_MODE, RADIO_OFF, clock_time};
use crate::ui::glyphs::shell_glyphs::{BELL, BELL_SLASH};
use crate::ui::status::QuietShown;

/// What a tile says under its name for `shown`.
pub(super) fn calm_state(shown: QuietShown, catalog: &Catalog) -> String {
    match shown {
        QuietShown::Off => catalog.text(RADIO_OFF).to_owned(),
        QuietShown::Quiet { until: Some(time) } => catalog.fill(CALM_UNTIL, [&clock_time(time)]),
        QuietShown::Quiet { until: None } => catalog.text(CALM_UNTIL_OFF).to_owned(),
        QuietShown::Presenting => catalog.text(CALM_PRESENTING).to_owned(),
        QuietShown::Focus { minutes_left } => catalog.fill(CALM_FOCUS_LEFT, [&minutes_left.to_string()]),
    }
}

impl QuickSettingsPanel {
    /// The Quiet mode and Focus tiles.
    pub(super) fn draw_calm_tiles(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        geometry: &Geometry,
        origin: LogicalPoint,
    ) -> Result<(), RenderError> {
        let tiles = [(Target::Quiet, QUIET_MODE, self.feed.quiet), (Target::Focus, FOCUS, self.feed.focus)];
        for ((target, name, shown), rect) in tiles.into_iter().zip(geometry.calm) {
            let rect = LogicalRect {
                left: rect.left + origin.x,
                top: rect.top + origin.y,
                right: rect.right + origin.x,
                bottom: rect.bottom + origin.y,
            };
            let look = TileLook {
                on: shown != QuietShown::Off,
                unavailable: false,
                hovered: self.hovered == Some(target),
                pressed: self.pressed == Some(target),
                split: None,
            };
            let state = calm_state(shown, self.catalog);
            let palette = self.frame.plate_palette(palette, !look.on);
            let ink = draw_toggle_tile(context, (palette, self.style), rect, (self.catalog.text(name), &state), look)?;
            let glyph = LogicalRect { left: rect.left + 12.0, top: rect.top + 12.0, right: rect.left + 32.0, bottom: rect.top + 32.0 };
            context.stroke_glyph(&BELL, glyph, ink, self.finish())?;
            if target == Target::Quiet && shown != QuietShown::Off {
                context.stroke_glyph(&BELL_SLASH, glyph, ink, self.finish())?;
            }
            self.focus_ring(context, palette, target, rect)?;
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::calm_state;
    use crate::locale::Catalog;
    use crate::ui::status::QuietShown;

    #[test]
    fn each_tile_says_its_own_state() {
        let english = Catalog::english();
        assert_eq!(calm_state(QuietShown::Off, english), "Off");
        assert_eq!(calm_state(QuietShown::Quiet { until: Some((15, 40)) }, english), "Until 15:40");
        assert_eq!(calm_state(QuietShown::Quiet { until: None }, english), "Until you turn it off");
        assert_eq!(calm_state(QuietShown::Presenting, english), "While presenting");
        assert_eq!(calm_state(QuietShown::Focus { minutes_left: 18 }, english), "18 min left");
    }
}
