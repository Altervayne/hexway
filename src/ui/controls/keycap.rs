//! The key chip: a key's name on a key block ("Esc", "Enter"), the one
//! component every key hint draws with. The block is a `surface_control` fill
//! in a `stroke_strong` outline; premium rounds it and adds a thin lower
//! edge, console chamfers it and stays flat. A chip is 16 DIP tall in a list
//! and 18 on a bar, never under 20 wide; one for a key that does not work now
//! has no fill and the faint ink. A chord is its chips joined by a plus,
//! keys that each do the same are joined by a slash, and a mouse gesture is
//! a chip with the mouse's picture before its word.

// -- Crate Imports --
use super::mouse_chip::{MOUSE_ROOM, SIDE, draw_mouse};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalPoint, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::shortcuts::Pointer;
use crate::ui::copy::KeyPart;

const PADDING_X: f32 = 4.0;
const MINIMUM_WIDTH: f32 = 20.0;
/// The room each side of the plus between two chips of a chord.
const JOIN_ROOM: f32 = 4.0;

/// What stands between two chips: a plus for keys held together, a slash
/// for keys either of which does the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Join {
    Together,
    Either,
}

impl Join {
    fn text(self) -> &'static str {
        match self {
            Join::Together => "+",
            Join::Either => "/",
        }
    }
}

/// How a chip looks: its height, and whether its key does not work now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct ChipLook {
    pub(in crate::ui) height: f32,
    pub(in crate::ui) disabled: bool,
}

impl ChipLook {
    /// In a list of shortcuts.
    pub(in crate::ui) const LIST: ChipLook = ChipLook { height: 16.0, disabled: false };
    /// On an instrument bar's hint.
    pub(in crate::ui) const BAR: ChipLook = ChipLook { height: 18.0, disabled: false };
}

/// A chip's width around text `text_width` wide.
pub(in crate::ui) fn keycap_width(text_width: f32) -> f32 {
    (text_width + PADDING_X * 2.0).ceil().max(MINIMUM_WIDTH)
}

/// The width of the chip for `part`, its text `text_width` wide.
fn chip_width(part: &KeyPart, text_width: f32) -> f32 {
    match part.pointer {
        Some(_) => keycap_width(text_width + MOUSE_ROOM),
        None => keycap_width(text_width),
    }
}

/// The width of the chord of `parts`: its chips and the pluses between.
pub(in crate::ui) fn chord_width(parts: &[KeyPart], measure: &dyn Fn(&str, TextStyle) -> f32) -> f32 {
    joined_width(parts, Join::Together, measure)
}

/// The width of `parts` as chips with `join` between them.
pub(in crate::ui) fn joined_width(parts: &[KeyPart], join: Join, measure: &dyn Fn(&str, TextStyle) -> f32) -> f32 {
    let chips: f32 = parts.iter().map(|part| chip_width(part, measure(&part.text, TextStyle::Label))).sum();
    let joins = parts.len().saturating_sub(1) as f32;
    chips + joins * (JOIN_ROOM * 2.0 + measure(join.text(), TextStyle::Label).ceil())
}

/// Draw a keycap reading `text`, vertically centred on `center_y`, starting at
/// `left` (or ending at `left` when `from_right`). Returns its bounds.
pub(in crate::ui) fn draw_keycap(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    style: BarStyle,
    text: &str,
    left: f32,
    center_y: f32,
    from_right: bool,
) -> Result<LogicalRect, RenderError> {
    let width = keycap_width(context.measure_text(text, TextStyle::Label).width);
    let left = if from_right { left - width } else { left };
    draw_block(context, (palette, style), (text, None), (left, width, center_y), ChipLook::LIST)
}

/// Draw the chord of `parts` as chips joined by pluses, from `left`,
/// vertically centred on `center_y`. Returns where it ends.
pub(in crate::ui) fn chip_chord(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    parts: &[KeyPart],
    (left, center_y): (f32, f32),
    look: ChipLook,
) -> Result<f32, RenderError> {
    chip_joined(context, (palette, style), (parts, Join::Together), (left, center_y), look)
}

/// Draw `parts` as chips with `join` between them, from `left`, vertically
/// centred on `center_y`. Returns where it ends.
pub(in crate::ui) fn chip_joined(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    (parts, join): (&[KeyPart], Join),
    (left, center_y): (f32, f32),
    look: ChipLook,
) -> Result<f32, RenderError> {
    let plus = context.measure_text(join.text(), TextStyle::Label).width.ceil();
    let ink = palette.text_tertiary;
    let mut right = left;
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            let room = LogicalRect {
                left: right + JOIN_ROOM,
                top: center_y - look.height / 2.0,
                right: right + JOIN_ROOM + plus,
                bottom: center_y + look.height / 2.0,
            };
            context.draw_text(join.text(), TextStyle::Label, room, ink, TextAlignment::Center)?;
            right = room.right + JOIN_ROOM;
        }
        let width = chip_width(part, context.measure_text(&part.text, TextStyle::Label).width);
        let bounds =
            draw_block(context, (palette, style), (&part.text, part.pointer), (right, width, center_y), look)?;
        right = bounds.right;
    }
    Ok(right)
}

/// The block, its word and, for a gesture, the mouse's picture, `width` wide
/// from `left`.
fn draw_block(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    (text, pointer): (&str, Option<Pointer>),
    (left, width, center_y): (f32, f32, f32),
    look: ChipLook,
) -> Result<LogicalRect, RenderError> {
    let bounds = LogicalRect {
        left,
        top: center_y - look.height / 2.0,
        right: left + width,
        bottom: center_y + look.height / 2.0,
    };
    let frame = match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius: 3.0 },
        BarStyle::Console => Shape::Chamfer { bounds, cut: 2.0 },
    };
    if !look.disabled {
        context.fill_shape(&frame, Fill::Solid(palette.surface_control))?;
    }
    let outline = if look.disabled && style == BarStyle::Console { palette.stroke_subtle } else { palette.stroke_strong };
    context.outline_shape(&frame, outline)?;
    if style == BarStyle::Premium && !look.disabled {
        let edge = LogicalRect {
            left: bounds.left + 2.0,
            top: bounds.bottom,
            right: bounds.right - 2.0,
            bottom: bounds.bottom + context.dpi_scale().device_pixel(),
        };
        context.fill_rect(edge, palette.stroke_subtle)?;
    }
    let ink = if look.disabled { palette.text_tertiary } else { palette.text_primary };
    let mut words = bounds;
    if let Some(pointer) = pointer {
        let origin = LogicalPoint { x: bounds.left + PADDING_X, y: center_y - SIDE / 2.0 };
        draw_mouse(context, pointer, origin, ink)?;
        words.left += PADDING_X + MOUSE_ROOM;
        words.right -= PADDING_X;
    }
    context.draw_text(text, TextStyle::Label, words, ink, TextAlignment::Center)?;
    Ok(bounds)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{chord_width, chip_width, keycap_width};
    use crate::render::{RenderDevice, TextStyle};
    use crate::shortcuts::Pointer;
    use crate::ui::copy::KeyPart;

    /// Every character 6 DIP wide.
    fn measure(text: &str, _: TextStyle) -> f32 {
        text.chars().count() as f32 * 6.0
    }

    fn part(text: &str) -> KeyPart {
        KeyPart { text: text.to_owned(), pointer: None }
    }

    #[test]
    fn a_chip_is_its_text_and_padding_and_never_under_twenty() {
        assert_eq!(keycap_width(30.2), 39.0);
        assert_eq!(keycap_width(6.0), 20.0, "a one-letter key keeps its square-ish shape");
        assert_eq!(keycap_width(0.0), 20.0);
    }

    #[test]
    fn the_keycaps_of_start_the_sheets_and_the_well_keep_their_measured_widths() {
        let device = RenderDevice::new().expect("a render device");
        let width = |text: &str| device.text_core().measure_context().measure_text(text, TextStyle::Label).width;
        for word in ["Esc", "Enter", "Ctrl", "Shift", "Alt", "Space", "Backspace", "Print Screen", "Maj", "Entr\u{e9}e"] {
            assert_eq!(keycap_width(width(word)), (width(word) + 8.0).ceil(), "{word} is as wide as it was");
        }
        assert_eq!(keycap_width(width("M")), 20.0, "only a one-letter key takes the least width");
    }

    #[test]
    fn a_mouse_chip_makes_room_for_its_picture() {
        let click = KeyPart { text: "Click".to_owned(), pointer: Some(Pointer::Click) };
        assert_eq!(chip_width(&click, 30.0), keycap_width(30.0) + 15.0);
    }

    #[test]
    fn a_chord_is_its_chips_and_a_plus_with_four_each_side_between_each() {
        let one = chord_width(&[part("Esc")], &measure);
        assert_eq!(one, keycap_width(18.0));
        let two = chord_width(&[part("Shift"), part("Arrows")], &measure);
        assert_eq!(two, keycap_width(30.0) + keycap_width(36.0) + 4.0 + 6.0 + 4.0);
        assert_eq!(chord_width(&[], &measure), 0.0);
    }
}
