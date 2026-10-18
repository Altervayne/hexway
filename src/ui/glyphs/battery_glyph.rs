//! The battery glyph on the set's 20-unit canvas: a body (rounded on
//! premium, corners cut on console), its nub and its fill, both filled, and
//! the charging bolt filled over a knock-out of the surface so it reads on
//! the fill. The fill is the level's tenth of ten units, snapped, at least
//! one device pixel above nothing; an unknown level leaves the body unlit
//! and empty. At or under 10 percent and not charging the body and fill turn
//! the accent: the one orange moment, since it needs the person. Never the
//! alert red.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, Glyph, GlyphFinish, GlyphStep, LogicalRect, RenderContext};
use crate::ui::status::BatteryShown;

use GlyphStep::{Arc, Close, Line, Move};

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph { canvas: 20.0, steps, parts: &[] }
}

/// A clockwise arc of radius `r` to `(x, y)`.
const fn arc(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc {
        x,
        y,
        radius: r,
        clockwise: true,
        large: false,
    }
}

/// The body: 2 to 16 across, 5.5 to 14.5 down.
const BODY: Glyph = glyph(&[
    Move(3.5, 5.5),
    Line(14.5, 5.5),
    arc(16.0, 7.0, 1.5),
    Line(16.0, 13.0),
    arc(14.5, 14.5, 1.5),
    Line(3.5, 14.5),
    arc(2.0, 13.0, 1.5),
    Line(2.0, 7.0),
    arc(3.5, 5.5, 1.5),
    Close,
]);
const CONSOLE_BODY: Glyph =
    glyph(&[Move(3.5, 5.5), Line(16.0, 5.5), Line(16.0, 13.0), Line(14.5, 14.5), Line(2.0, 14.5), Line(2.0, 7.0), Close]);

const NUB: Glyph = glyph(&[Move(16.5, 8.0), Line(18.0, 8.0), Line(18.0, 12.0), Line(16.5, 12.0), Close]);

pub(in crate::ui) const BOLT: Glyph = glyph(&[
    Move(10.0, 4.0),
    Line(6.5, 10.5),
    Line(9.5, 10.5),
    Line(8.5, 16.0),
    Line(13.0, 9.0),
    Line(10.0, 9.0),
    Close,
]);

/// The fill's start and its full length across, and its band down, in
/// canvas units.
const FILL_LEFT: f32 = 4.0;
const FILL_LENGTH: f32 = 10.0;
const FILL_TOP: f32 = 7.5;
const FILL_BOTTOM: f32 = 12.5;

/// The fill's rect in `bounds` for `percent`, snapped to device pixels and
/// at least one wide above nothing; `None` at nothing.
pub(in crate::ui) fn fill_rect(bounds: LogicalRect, percent: u8, pixel: f32) -> Option<LogicalRect> {
    if percent == 0 {
        return None;
    }
    let unit = bounds.width() / 20.0;
    let left = bounds.left + FILL_LEFT * unit;
    let wanted = FILL_LENGTH * unit * f32::from(percent.min(100)) / 100.0;
    let snapped = ((wanted / pixel).round() * pixel).max(pixel);
    Some(LogicalRect {
        left,
        top: bounds.top + FILL_TOP * unit,
        right: left + snapped,
        bottom: bounds.top + FILL_BOTTOM * unit,
    })
}

/// Draw the battery in `bounds` as `battery` shows it.
pub(in crate::ui) fn draw_battery(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    battery: &BatteryShown,
    colour: Color,
    palette: &Palette,
    finish: GlyphFinish,
) -> Result<(), RenderError> {
    let ink = match battery.percent {
        None => palette.text_disabled,
        Some(_) if battery.low() => palette.accent,
        Some(_) => colour,
    };
    let body = match finish {
        GlyphFinish::Round => &BODY,
        GlyphFinish::Square => &CONSOLE_BODY,
    };
    context.stroke_glyph(body, bounds, ink, finish)?;
    context.fill_glyph(&NUB, bounds, ink)?;
    let pixel = context.dpi_scale().device_pixel();
    if let Some(fill) = battery.percent.and_then(|percent| fill_rect(bounds, percent, pixel)) {
        context.fill_rect(fill, ink)?;
    }
    if battery.charging {
        context.stroke_glyph(&BOLT, bounds, palette.surface_base, finish)?;
        context.fill_glyph(&BOLT, bounds, colour)?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BODY, BOLT, CONSOLE_BODY, NUB, fill_rect};
    use crate::render::{GlyphStep, LogicalRect};

    #[test]
    fn every_point_sits_on_the_canvas() {
        for glyph in [BODY, CONSOLE_BODY, NUB, BOLT] {
            for step in glyph.steps {
                if let GlyphStep::Move(x, y) | GlyphStep::Line(x, y) | GlyphStep::Arc { x, y, .. } = *step {
                    assert!((1.0..=19.0).contains(&x) && (1.0..=19.0).contains(&y), "({x}, {y})");
                }
            }
        }
    }

    #[test]
    fn the_fill_grows_with_the_level_snapped_and_never_vanishes_above_nothing() {
        let box_20 = LogicalRect { left: 100.0, top: 10.0, right: 120.0, bottom: 30.0 };
        assert_eq!(fill_rect(box_20, 0, 1.0), None);
        let full = fill_rect(box_20, 100, 1.0).expect("a fill");
        assert_eq!((full.left, full.right, full.top, full.bottom), (104.0, 114.0, 17.5, 22.5));
        let half = fill_rect(box_20, 50, 1.0).expect("a fill");
        assert_eq!(half.right - half.left, 5.0);
        let sliver = fill_rect(box_20, 1, 0.8).expect("one percent still shows");
        assert!((sliver.right - sliver.left - 0.8).abs() < 1e-4, "one device pixel at 125 percent");
        let wide = fill_rect(box_20, 200, 1.0).expect("a fill");
        assert_eq!(wide.right, 114.0, "never past the body");
        let snapped = fill_rect(box_20, 33, 0.5).expect("a fill");
        let pixels = (snapped.right - snapped.left) / 0.5;
        assert!((pixels - pixels.round()).abs() < 1e-4, "whole device pixels");
    }
}
