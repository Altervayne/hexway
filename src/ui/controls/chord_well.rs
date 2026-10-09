//! The hotkey row's well: the chord as keycaps, or a line saying there is
//! none. While it records, it takes the field's focus look and says what to
//! do, then shows the modifiers held as they go down. Its width comes from
//! the widest text and chord it can show.

// -- Crate Imports --
use super::keycap::{draw_keycap, keycap_width};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};

const WELL_MINIMUM_WIDTH: f32 = 168.0;
pub(in crate::ui) const WELL_HEIGHT: f32 = 32.0;
const INSET: f32 = 8.0;
const KEY_GAP: f32 = 4.0;
/// After the held modifiers while recording: more keys are to come.
const MORE: &str = "...";

/// What the well shows.
pub(in crate::ui) enum WellContent<'a> {
    /// The keys of a chord, in order.
    Keys(&'a [&'a str]),
    /// No chord: `text` says so.
    Empty(&'a str),
    /// Recording: the modifiers held so far, or `prompt` while none are.
    Recording {
        held: &'a [&'a str],
        prompt: &'a str,
    },
}

/// The well's width to hold each of `texts` and each of `chords` as
/// keycaps followed by the recording mark, never under its least width.
pub(in crate::ui) fn well_width(
    measure: &dyn Fn(&str, TextStyle) -> f32,
    texts: &[&str],
    chords: &[&[&str]],
) -> f32 {
    let text = texts
        .iter()
        .map(|text| measure(text, TextStyle::Caption))
        .fold(0.0, f32::max);
    let chord = chords
        .iter()
        .map(|keys| {
            keys.iter()
                .map(|key| keycap_width(measure(key, TextStyle::Label)) + KEY_GAP)
                .sum::<f32>()
                + measure(MORE, TextStyle::Caption)
        })
        .fold(0.0, f32::max);
    (text.max(chord) + INSET * 2.0)
        .ceil()
        .max(WELL_MINIMUM_WIDTH)
}

/// Draw the well at `bounds`.
pub(in crate::ui) fn draw_chord_well(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    bounds: LogicalRect,
    content: &WellContent<'_>,
    disabled: bool,
) -> Result<(), RenderError> {
    let shape = match style {
        BarStyle::Premium => Shape::RoundedRect {
            bounds,
            radius: 6.0,
        },
        BarStyle::Console => Shape::Rect(bounds),
    };
    let recording = matches!(content, WellContent::Recording { .. });
    let fill = if disabled {
        palette.surface_raised
    } else {
        palette.surface_control
    };
    context.fill_shape(&shape, Fill::Solid(fill))?;
    let outline = if recording {
        palette.accent
    } else {
        palette.stroke_subtle
    };
    context.outline_shape(&shape, outline)?;
    if recording {
        context.fill_rect(
            LogicalRect {
                left: bounds.left + 4.0,
                top: bounds.bottom - 2.0,
                right: bounds.right - 4.0,
                bottom: bounds.bottom,
            },
            palette.accent,
        )?;
    }
    let inner = LogicalRect {
        left: bounds.left + INSET,
        right: bounds.right - INSET,
        ..bounds
    };
    let center_y = (bounds.top + bounds.bottom) / 2.0;
    let keys: &[&str] = match content {
        WellContent::Keys(keys) => keys,
        WellContent::Empty(text)
        | WellContent::Recording {
            held: [],
            prompt: text,
        } => {
            return context.draw_text(
                text,
                TextStyle::Caption,
                inner,
                palette.text_tertiary,
                TextAlignment::Leading,
            );
        }
        WellContent::Recording { held, .. } => held,
    };
    let mut left = inner.left;
    context.with_clip(inner, |context| {
        for key in keys {
            let cap = draw_keycap(context, palette, style, key, left, center_y, false)?;
            left = cap.right + KEY_GAP;
        }
        if recording {
            let rest = LogicalRect { left, ..inner };
            context.draw_text(
                MORE,
                TextStyle::Caption,
                rest,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
        }
        Ok(())
    })
}
