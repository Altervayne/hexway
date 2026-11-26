//! A module logo drawn in a box: the brackets from Hexway's hinted row for
//! the box's pixels, so they are the same pixels as Hexway's logo at every
//! size, then the tabs and the motif as vector figures in the row's own
//! square. Every row is an even number of pixels on whole pixels, so the
//! motif's centre falls on the brackets' centre exactly.

// -- Crate Imports --
use super::logo::SMALLEST_BOX;
use super::logo_rows::{RowFit, logo_layout};
use super::module_logos::{ModuleLogo, TABS};
use crate::render::theme::LogoInks;
use crate::render::{Color, Error as RenderError, LogicalPoint, LogicalRect, RenderContext};

/// `logo` in `inks` at `opacity`, centred in the square `bounds`, grown to
/// 16 DIP when smaller, as Hexway's logo is.
#[cfg_attr(not(test), expect(dead_code, reason = "no surface shows a module logo yet"))]
pub(in crate::ui) fn draw_module_logo(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    logo: ModuleLogo,
    inks: &LogoInks,
    opacity: f32,
) -> Result<(), RenderError> {
    let center = LogicalPoint {
        x: (bounds.left + bounds.right) / 2.0,
        y: (bounds.top + bounds.bottom) / 2.0,
    };
    let layout = logo_layout(center, bounds.width().max(SMALLEST_BOX), context.dpi_scale(), RowFit::Nearest);
    let faded = |ink: Color| ink.with_alpha(ink.alpha * opacity);
    context.fill_glyph(&layout.brackets, layout.bounds, faded(inks.brackets))?;
    context.fill_glyph(&TABS, layout.bounds, faded(inks.bar))?;
    for (figure, ink) in logo.motif() {
        context.fill_glyph(figure, layout.bounds, faded(ink.of(inks)))?;
    }
    Ok(())
}
