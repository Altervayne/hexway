//! The selected range as drawn on the timeline: an accent wash over the ruler
//! and the bar with a hairline at each end, its length centred on it when it
//! fits, and for each cut point set its key letter at the ruler's top. A lone
//! point is its hairline and letter. The handles and the Cut pill are drawn
//! over the chips and the playhead (`timeline_draw`, `cut_draw`).

// -- Crate Imports --
use super::range::Band;
use super::readout::time_text;
use super::timeline::Timeline;
use super::timeline_draw::LABEL_LEAD;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::{VIDEO_KEY_IN, VIDEO_KEY_OUT};

/// A cut point's letter room.
const POINT_LABEL: f32 = 20.0;
/// Where the length sits under the timeline's top, its height, and the room it
/// leaves each side of the band.
const LENGTH_TOP: f32 = 22.0;
const LENGTH_HEIGHT: f32 = 16.0;
const LENGTH_ROOM: f32 = 8.0;

/// The range `band`, if any, and each of `points` set: the wash and the
/// length, then every end's hairline and the key letters.
pub(super) fn draw_range(
    context: &mut RenderContext<'_>,
    (palette, catalog): (&Palette, &Catalog),
    timeline: &Timeline,
    (points, band): ((Option<u64>, Option<u64>), Option<Band>),
) -> Result<(), RenderError> {
    let pixel = context.dpi_scale().device_pixel();
    let hairline = |context: &mut RenderContext<'_>, ms: u64| {
        let x = context.dpi_scale().snap(timeline.x_of(ms));
        let whole = timeline.range_rect((ms, ms));
        context.fill_rect(LogicalRect { left: x, right: x + pixel, ..whole }, palette.accent)
    };
    if let Some(band) = band {
        let wash = timeline.range_rect((band.from, band.to));
        context.fill_rect(wash, palette.accent_wash_strong)?;
        hairline(context, band.from)?;
        hairline(context, band.to)?;
        let length = time_text(band.to - band.from, catalog.decimal());
        let width = context.measure_text(&length, TextStyle::CaptionStrong).width.ceil();
        if width + LENGTH_ROOM * 2.0 <= wash.width() {
            let top = timeline.area.top + LENGTH_TOP;
            let place = LogicalRect { top, bottom: top + LENGTH_HEIGHT, ..wash };
            context.draw_text(&length, TextStyle::CaptionStrong, place, palette.text_primary, TextAlignment::Center)?;
        }
    }
    for (point, key, trailing) in [(points.0, VIDEO_KEY_IN, false), (points.1, VIDEO_KEY_OUT, true)] {
        let Some(ms) = point else {
            continue;
        };
        hairline(context, ms)?;
        let x = context.dpi_scale().snap(timeline.x_of(ms));
        let top = timeline.area.top + 1.0;
        let (left, alignment) = if trailing { (x - LABEL_LEAD - POINT_LABEL, TextAlignment::Trailing) } else { (x + LABEL_LEAD, TextAlignment::Leading) };
        let place = LogicalRect { left, top, right: left + POINT_LABEL, bottom: top + 16.0 };
        context.draw_text(catalog.text(key), TextStyle::CaptionStrong, place, palette.accent, alignment)?;
    }
    Ok(())
}
