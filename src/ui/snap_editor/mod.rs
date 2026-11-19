//! The Hexsnap editor as drawn: its background, and the Close cell at the
//! right end of the caption band, drawn as every Hexway caption's Close is,
//! its plate under the pointer and its glyph dimmed while the window is not
//! in front.

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::controls::{CaptionButtonState, CaptionGlyph, draw_caption_button};

/// The caption band along the top, which drags the window.
pub const EDITOR_CAPTION_HEIGHT: f32 = 40.0;
/// The Close cell's width, every caption button's.
const CLOSE_WIDTH: f32 = 46.0;

/// How the Close cell draws now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditorCaption {
    pub hovered: bool,
    pub pressed: bool,
    /// The window is the one in front.
    pub active: bool,
}

/// The Close cell of a window `width` DIPs across.
pub fn editor_close_cell(width: f32) -> LogicalRect {
    LogicalRect { left: width - CLOSE_WIDTH, top: 0.0, right: width, bottom: EDITOR_CAPTION_HEIGHT }
}

/// Draw the editor in a window `width` DIPs across, over its background.
pub fn draw_snap_editor(
    context: &mut RenderContext<'_>,
    palette: &Palette,
    width: f32,
    caption: EditorCaption,
) -> Result<(), RenderError> {
    let state = CaptionButtonState { hovered: caption.hovered, pressed: caption.pressed, active: caption.active };
    draw_caption_button(context, palette, editor_close_cell(width), CaptionGlyph::Close, state)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EDITOR_CAPTION_HEIGHT, editor_close_cell};
    use crate::render::LogicalRect;

    #[test]
    fn the_close_cell_is_a_caption_button_at_the_band_s_right_end() {
        let cell = editor_close_cell(720.0);
        assert_eq!(cell, LogicalRect { left: 674.0, top: 0.0, right: 720.0, bottom: 40.0 });
        assert_eq!(cell.bottom, EDITOR_CAPTION_HEIGHT);
    }
}
