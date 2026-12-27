//! How high the capitals and figures of a style stand on their baseline, as
//! designed and as drawn, for what is centred by its letters.

// -- Crate Imports --
use super::geometry::{DpiScale, LogicalSize};
use super::text::TextCore;
use super::text_style::{TextAlignment, TextStyle};

impl TextCore {
    /// How high a capital or a figure of `style` stands on its baseline, with
    /// no more than a flat one's height: a round one reaches a little further,
    /// and is drawn as high as the others.
    pub(super) fn capital_height(&self, style: TextStyle) -> f32 {
        let measured = self.capitals.get(style.index()).map(|height| *height.get_or_init(|| self.measure_capital(style)));
        measured.unwrap_or_default()
    }

    /// The same as it is drawn at `scale`: a whole number of pixels, of a letter
    /// whose own size is taken as a whole number of them first.
    pub(super) fn drawn_capital(&self, style: TextStyle, scale: DpiScale) -> f32 {
        let size = style.spec().size;
        scale.snap(self.capital_height(style) * scale.snap(size) / size)
    }

    /// The height of the ink of a flat capital in `style`, or of a flat figure
    /// where the style draws figures only: a font may cut the two at different
    /// heights, which shows at that size. Zero when it cannot be measured.
    fn measure_capital(&self, style: TextStyle) -> f32 {
        const ROOM: LogicalSize = LogicalSize { width: 1000.0, height: 1000.0 };
        let letter = if style == TextStyle::Numeral { "1" } else { "H" };
        let Ok(layout) = self.create_draw_layout(letter, style, ROOM, TextAlignment::Center) else {
            return 0.0;
        };
        // SAFETY: a valid layout reports its ink overhangs.
        unsafe { layout.GetOverhangMetrics() }.map_or(0.0, |overhang| ROOM.height + overhang.top + overhang.bottom)
    }
}
