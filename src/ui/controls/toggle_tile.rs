//! The toggle tile the quick settings panel turns a radio on and off with:
//! a plate that fills with the accent while on, the caller's glyph at its
//! start, its name over its state, and, for Wi-Fi, a split at its end that
//! opens Windows' own list. Waiting for Windows, it says so and takes no
//! click; unavailable, it dims and takes none either. Only a real toggle
//! draws as one.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::glyphs::glyph_edit::CHEVRON_RIGHT;

/// The split's width at the tile's end.
const SPLIT: f32 = 28.0;

/// How a tile draws now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) struct TileLook {
    pub(in crate::ui) on: bool,
    pub(in crate::ui) unavailable: bool,
    pub(in crate::ui) hovered: bool,
    pub(in crate::ui) pressed: bool,
    /// The split at its end, hovered and pressed, when it has one.
    pub(in crate::ui) split: Option<(bool, bool)>,
}

/// The tile's plate shape.
fn tile_shape(style: BarStyle, bounds: LogicalRect) -> Shape {
    match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: 8.0 },
        BarStyle::Console => Shape::Chamfer { bounds, cut: 4.0 },
    }
}

/// Draw a tile in `bounds` with `name` over `state`, and return the colour
/// its glyph takes; the caller draws the glyph at (12, 12).
pub(in crate::ui) fn draw_toggle_tile(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    bounds: LogicalRect,
    (name, state): (&str, &str),
    look: TileLook,
) -> Result<Color, RenderError> {
    let fill = match (look.unavailable, look.on, look.pressed || look.hovered) {
        (true, ..) => palette.surface_raised,
        (false, true, true) => palette.accent_hover,
        (false, true, false) => palette.accent,
        (false, false, true) => palette.surface_pressed,
        (false, false, false) => palette.surface_control,
    };
    context.fill_shape(&tile_shape(style, bounds), Fill::Solid(fill))?;
    let (ink, second) = match (look.unavailable, look.on) {
        (true, _) => (palette.text_disabled, palette.text_disabled),
        (false, true) => (palette.on_accent, palette.on_accent),
        (false, false) => (palette.text_primary, palette.text_secondary),
    };
    let words_right = if look.split.is_some() { bounds.right - SPLIT - 6.0 } else { bounds.right - 12.0 };
    let line = |top: f32, height: f32| LogicalRect {
        left: bounds.left + 12.0,
        top: bounds.top + top,
        right: words_right,
        bottom: bounds.top + top + height,
    };
    context.draw_text(name, TextStyle::CaptionStrong, line(32.0, 18.0), ink, TextAlignment::Leading)?;
    context.draw_text(state, TextStyle::Caption, line(50.0, 16.0), second, TextAlignment::Leading)?;
    if let Some((hovered, pressed)) = look.split {
        let split = LogicalRect {
            left: bounds.right - SPLIT,
            ..bounds
        };
        if (hovered || pressed) && !look.unavailable {
            let plate = if look.on { palette.accent_pressed } else { palette.surface_pressed };
            context.with_clip(split, |context| context.fill_shape(&tile_shape(style, bounds), Fill::Solid(plate)))?;
        }
        let pixel = context.dpi_scale().device_pixel();
        let divider = LogicalRect {
            left: split.left,
            top: bounds.top + 12.0,
            right: split.left + pixel,
            bottom: bounds.bottom - 12.0,
        };
        let line_colour = if look.on { palette.accent_pressed } else { palette.stroke_subtle };
        context.fill_rect(divider, line_colour)?;
        let middle = ((split.left + split.right) / 2.0, (split.top + split.bottom) / 2.0);
        let chevron = LogicalRect {
            left: middle.0 - 8.0,
            top: middle.1 - 8.0,
            right: middle.0 + 8.0,
            bottom: middle.1 + 8.0,
        };
        let finish = match style {
            BarStyle::Premium => GlyphFinish::Round,
            BarStyle::Console => GlyphFinish::Square,
        };
        let chevron_ink = if look.on { palette.on_accent } else { palette.text_secondary };
        context.stroke_glyph(&CHEVRON_RIGHT, chevron, chevron_ink, finish)?;
    }
    Ok(ink)
}
