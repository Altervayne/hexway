//! The dim over a frozen screen round what a capture would take:
//! `surface_base` at the dim alpha everywhere but the lit area, which shows
//! the frozen pixels as they are. With nothing lit the whole screen dims.

// -- Crate Imports --
use crate::render::theme::{DIM_ALPHA, Palette};
use crate::render::{Error as RenderError, LogicalRect, RenderContext};

/// Dim the overlay, `screen` in its DIPs, all but `lit`.
pub(in crate::ui) fn draw_dim(
    context: &mut RenderContext<'_>,
    palette: &Palette,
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
    use super::dim_bands;
    use crate::render::LogicalRect;

    const SCREEN: LogicalRect = LogicalRect { left: 0.0, top: 0.0, right: 1280.0, bottom: 720.0 };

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
