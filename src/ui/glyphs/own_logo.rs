//! The logo that stands for one of Hexway's own windows, on no plate, as
//! Alt+Tab and the shortcuts show the program's icon: in the window list at
//! the app icons' size, and as that window's icon when the program carries
//! none.

// -- Crate Imports --
use super::logo::{BRAND_BAR, BRAND_BRACKETS, draw_logo_fitted};
use super::logo_rows::RowFit;
use crate::render::theme::LogoInks;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::glyphs::draw_logo;

/// The logo filling the icon box `bounds` in `inks` at `opacity`, as an app's
/// icon is.
pub(in crate::ui) fn draw_own_logo(
    context: &mut RenderContext<'_>,
    bounds: LogicalRect,
    inks: &LogoInks,
    opacity: f32,
) -> Result<(), RenderError> {
    draw_logo(context, bounds, inks, opacity)
}

/// The own window icon when the program carries none: the largest row within
/// the whole drawing, on no plate, since a bitmap cuts whatever overhangs it.
/// It is the shipped file, so it keeps the brand pair whatever the theme.
pub fn paint_own_icon(context: &mut RenderContext<'_>) -> Result<(), RenderError> {
    let size = context.bar_size();
    let bounds = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: size.width,
        bottom: size.height,
    };
    let brand = LogoInks { brackets: BRAND_BRACKETS, bar: BRAND_BAR, ..LogoInks::CORRIDOR };
    draw_logo_fitted(context, bounds, &brand, 1.0, RowFit::Within)
}
