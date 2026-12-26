//! How the control bar's parts look: the raised plate with its shadow, the
//! record dot (red, the paused colour, or idle), words, dividers, buttons on
//! the control plate (Stop on the pressed one, Discard quiet until the
//! pointer is on it, the confirm's Discard dim until armed and then solid
//! red), and the sound mutes, slashed while muted and dim for a track not
//! recorded.

// -- Crate Imports --
use super::record_bar::{BUTTON_HEIGHT, DIVIDER, DOT, Dot, Ink, MARK, Mark, Piece, Tone};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment,
    TextStyle,
};
use crate::screen_tools::Track;
use crate::ui::controls::{centred_box, control_plate};
use crate::ui::glyphs::shell_glyphs::MICROPHONE;
use crate::ui::glyphs::status_glyphs::SPEAKER;
use crate::ui::instruments::record_parts::{draw_dot, draw_slash};

/// How dim the confirm's Discard is while it arms.
const ARMING_OPACITY: f32 = 0.55;
/// A mute's glyph.
const MUTE_GLYPH: f32 = 16.0;

/// The bar's plate: the raised gradient, its frame, and its shadow in the
/// premium style.
pub(super) fn draw_plate(context: &mut RenderContext<'_>, (palette, style): (&Palette, BarStyle), bounds: LogicalRect) -> Result<(), RenderError> {
    let plate = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: 8.0 },
        BarStyle::Console => Shape::Chamfer { bounds, cut: 6.0 },
    };
    if style == BarStyle::Premium {
        context.draw_shadow(&[plate], Shadow { offset: LogicalPoint { x: 0.0, y: 2.0 }, blur: 8.0, color: palette.shadow_key })?;
    }
    context.fill_shape(&plate, Fill::VerticalGradient { top: palette.raised_top, bottom: palette.raised_bottom })?;
    context.outline_shape(&plate, if style == BarStyle::Premium { palette.stroke_subtle } else { palette.stroke_strong })
}

/// One part in `bounds`, `lit` under the pointer and `pressed`.
pub(super) fn draw_piece(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    (bounds, piece): (LogicalRect, &Piece),
    (lit, pressed): (bool, bool),
) -> Result<(), RenderError> {
    let finish = if style == BarStyle::Premium { GlyphFinish::Round } else { GlyphFinish::Square };
    match piece {
        Piece::Dot(dot) => {
            let colour = match dot {
                Dot::Idle => palette.text_tertiary,
                Dot::Live => palette.status_critical,
                Dot::Paused => palette.recording_paused,
            };
            draw_dot(context, style, (bounds, DOT), colour)
        }
        Piece::Words { text, style: text_style, ink } => {
            let colour = match ink {
                Ink::Primary => palette.text_primary,
                Ink::Secondary => palette.text_secondary,
                Ink::Paused => palette.written.recording_paused,
            };
            let words = LogicalRect { right: bounds.right + 1.0, ..bounds };
            context.draw_text(text, *text_style, words, colour, TextAlignment::Leading)
        }
        Piece::Room(_) => Ok(()),
        Piece::Divider => {
            let middle = (bounds.top + bounds.bottom) / 2.0;
            let line = LogicalRect { top: middle - DIVIDER / 2.0, bottom: middle + DIVIDER / 2.0, ..bounds };
            context.fill_rect(line, palette.stroke_subtle)
        }
        Piece::Button { mark, label, tone, .. } => {
            let (fill, ink) = match (tone, pressed, lit) {
                (Tone::Critical { armed: true }, ..) => (Some(palette.status_critical), palette.written.on_critical),
                (Tone::Critical { armed: false }, ..) => (None, palette.status_critical.with_alpha(ARMING_OPACITY)),
                (_, true, _) => (Some(palette.surface_pressed), palette.text_primary),
                (Tone::Quiet, false, true) => (Some(palette.surface_control), palette.written.critical),
                (Tone::Quiet, false, false) => (None, palette.text_tertiary),
                (Tone::Firm, false, _) => (Some(palette.surface_pressed), palette.text_primary),
                (Tone::Plain, false, true) => (Some(palette.plate_hover), palette.text_primary),
                (Tone::Plain, false, false) => (Some(palette.surface_control), palette.text_primary),
            };
            let plate = control_plate(style, bounds, 6.0);
            if let Some(fill) = fill {
                context.fill_shape(&plate, Fill::Solid(fill))?;
            }
            if let Tone::Critical { armed: false } = tone {
                context.outline_shape(&plate, palette.status_critical.with_alpha(ARMING_OPACITY))?;
            }
            let mut left = bounds.left + 10.0;
            let mark_box = centred_box(LogicalRect { left, right: left + MARK, ..bounds }, MARK);
            match mark {
                Mark::None => {}
                Mark::Glyph(glyph) => context.stroke_glyph(glyph, mark_box, ink, finish)?,
                Mark::Stop => context.fill_shape(&control_plate(style, centred_box(mark_box, DOT), 1.0), Fill::Solid(palette.status_critical))?,
            }
            if *mark != Mark::None {
                left = mark_box.right + 6.0;
            }
            let words = LogicalRect { left, top: bounds.top, right: bounds.right - 10.0 + 1.0, bottom: bounds.top + BUTTON_HEIGHT };
            context.draw_text(label, TextStyle::Body, words, ink, TextAlignment::Leading)
        }
        Piece::Mute { track, recorded, muted } => {
            let glyph = match track {
                Track::Microphone => &MICROPHONE,
                Track::SystemSound => &SPEAKER,
            };
            let glyph_box = centred_box(bounds, MUTE_GLYPH);
            let (plate, ink, slash) = match (recorded, muted) {
                (false, _) => (None, palette.text_disabled, Some(palette.text_disabled)),
                (true, true) => (Some(palette.surface_control), palette.text_secondary, Some(palette.status_critical)),
                (true, false) => (Some(palette.accent_wash), palette.written.accent, None),
            };
            let plate = if lit && *recorded { Some(palette.surface_pressed) } else { plate };
            if let Some(plate) = plate {
                context.fill_shape(&control_plate(style, bounds, 6.0), Fill::Solid(plate))?;
            }
            context.stroke_glyph(glyph, glyph_box, ink, finish)?;
            slash.map_or(Ok(()), |colour| draw_slash(context, glyph_box, colour))
        }
    }
}
