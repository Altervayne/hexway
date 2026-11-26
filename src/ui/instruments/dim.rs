//! The dim over a frozen screen round what a capture would take:
//! `surface_base` at the dim alpha everywhere but the lit area, which shows
//! the frozen pixels as they are. With nothing lit the whole screen dims.

// -- Crate Imports --
use crate::render::theme::{DIM_ALPHA, InstrumentPalette};
use crate::render::{Error as RenderError, LogicalRect, RenderContext};

/// Dim the overlay, `screen` in its DIPs, all but `lit`.
pub(in crate::ui) fn draw_dim(
    context: &mut RenderContext<'_>,
    palette: &InstrumentPalette,
    screen: LogicalRect,
    lit: Option<LogicalRect>,
) -> Result<(), RenderError> {
    let dim = palette.surface_base.with_alpha(DIM_ALPHA);
    for band in dim_bands(screen, lit) {
        context.fill_rect(band, dim)?;
    }
    Ok(())
}

/// The bands that cover `screen` round `lit`: above, below, left and right
/// of it, each left out when empty; the whole screen when nothing is lit.
fn dim_bands(screen: LogicalRect, lit: Option<LogicalRect>) -> Vec<LogicalRect> {
    let Some(lit) = lit else {
        return vec![screen];
    };
    let hole = LogicalRect {
        left: lit.left.clamp(screen.left, screen.right),
        top: lit.top.clamp(screen.top, screen.bottom),
        right: lit.right.clamp(screen.left, screen.right),
        bottom: lit.bottom.clamp(screen.top, screen.bottom),
    };
    let bands = [
        LogicalRect { bottom: hole.top, ..screen },
        LogicalRect { top: hole.bottom, ..screen },
        LogicalRect { left: screen.left, right: hole.left, top: hole.top, bottom: hole.bottom },
        LogicalRect { left: hole.right, right: screen.right, top: hole.top, bottom: hole.bottom },
    ];
    bands.into_iter().filter(|band| band.right > band.left && band.bottom > band.top).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{dim_bands, draw_dim};
    use crate::render::theme::{DIM_ALPHA, InstrumentPalette, Palette};
    use crate::render::{Color, LogicalRect, RenderDevice};

    const SCREEN: LogicalRect = LogicalRect { left: 0.0, top: 0.0, right: 1280.0, bottom: 720.0 };

    #[test]
    fn the_dim_over_a_white_screen_is_dark_whatever_the_live_ground() {
        let device = RenderDevice::new().expect("a render device");
        let (live, instrument) = (Palette::CORRIDOR_LIGHT, InstrumentPalette::new(Palette::CORRIDOR));
        let side = 16.0;
        let whole = LogicalRect { left: 0.0, top: 0.0, right: side, bottom: side };
        let drawn = device
            .draw_pixels(16, 96, |context| {
                context.fill_rect(whole, Color::from_rgb8(255, 255, 255))?;
                draw_dim(context, &instrument, whole, None)
            })
            .expect("drawn");
        let pixel = &drawn.bytes()[(8 * 16 + 8) * 4..][..4];
        let over_white = |base: f32| ((1.0 - DIM_ALPHA) + DIM_ALPHA * base) * 255.0;
        for (found, base) in pixel[..3].iter().zip([instrument.surface_base.blue, instrument.surface_base.green, instrument.surface_base.red]) {
            assert!((f32::from(*found) - over_white(base)).abs() <= 3.0, "the dark base veils the white: {pixel:?}");
            assert!(*found < 140, "dark, not milk: {pixel:?}");
        }
        assert!(over_white(live.surface_base.red) > 230.0, "a live light base would have left the screen white");
    }

    fn area(bands: &[LogicalRect]) -> f32 {
        bands.iter().map(|band| (band.right - band.left) * (band.bottom - band.top)).sum()
    }

    #[test]
    fn the_dim_covers_everything_but_the_lit_area_and_nothing_twice() {
        let lit = LogicalRect { left: 100.0, top: 200.0, right: 400.0, bottom: 300.0 };
        let bands = dim_bands(SCREEN, Some(lit));
        assert_eq!(bands.len(), 4);
        assert_eq!(area(&bands), 1280.0 * 720.0 - 300.0 * 100.0);
        assert_eq!(dim_bands(SCREEN, None), [SCREEN], "nothing lit: the whole screen dims");
    }

    #[test]
    fn an_area_reaching_past_the_screen_lifts_the_dim_to_its_edge_and_one_off_it_leaves_it_whole() {
        let past = LogicalRect { left: -50.0, top: -50.0, right: 400.0, bottom: 300.0 };
        let bands = dim_bands(SCREEN, Some(past));
        assert_eq!(area(&bands), 1280.0 * 720.0 - 400.0 * 300.0);
        assert_eq!(bands.len(), 2, "only below and right of it");
        let elsewhere = LogicalRect { left: 2000.0, top: 100.0, right: 2400.0, bottom: 300.0 };
        assert_eq!(area(&dim_bands(SCREEN, Some(elsewhere))), 1280.0 * 720.0);
    }
}
