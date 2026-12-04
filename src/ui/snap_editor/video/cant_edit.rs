//! The window that takes the editor's place when a recording cannot be
//! edited (this Windows has no H.264 decoder, or the file has no index): its
//! title bar, a warning glyph, the plain words of why, and two buttons that
//! still serve the person, Open and Show in folder. Nothing of the editor
//! draws, so nothing of it answers.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, GlyphFinish, LogicalPoint, LogicalRect, LogicalSize, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, ButtonState, button_width, centred_box, draw_button, wrap};
use crate::ui::copy::{SNAP_OPEN, SNAP_SHOW_IN_FOLDER, VIDEO_CANT_BODY, VIDEO_CANT_TITLE};
use crate::ui::glyphs::editor_glyphs::WARNING;
use crate::ui::snap_editor::EditorView;
use crate::ui::snap_editor::draw::rule_ink;
use crate::ui::snap_editor::layout::EDITOR_CAPTION_HEIGHT;
use crate::ui::snap_editor::target::EditorTarget;

/// The warning glyph's side, the room between the parts, the widest the
/// explanation runs and a line's height.
const GLYPH: f32 = 32.0;
const GAP: f32 = 12.0;
const BUTTONS_LEAD: f32 = 8.0;
const BUTTON_GAP: f32 = 8.0;
const BODY_WIDTH: f32 = 420.0;
const TITLE_HEIGHT: f32 = 20.0;
const LINE_HEIGHT: f32 = 16.0;
/// The room kept at the window's sides.
const SIDE: f32 = 48.0;

/// What the two buttons ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CannotEditAct {
    /// Open the recording in the program that plays it.
    Open,
    ShowInFolder,
}

/// The block's boxes in a body `size` across: the glyph, the title, each
/// line of the explanation and the two buttons, centred together.
#[derive(Clone, Debug, PartialEq)]
struct Block {
    glyph: LogicalRect,
    title: LogicalRect,
    lines: Vec<LogicalRect>,
    open: LogicalRect,
    show: LogicalRect,
}

/// Lay the block out in `body`, its explanation in `lines` lines, the two
/// buttons `widths` across.
fn block_in(body: LogicalRect, lines: usize, widths: (f32, f32)) -> Block {
    let across = body.right - body.left;
    let height = GLYPH + GAP + TITLE_HEIGHT + GAP + LINE_HEIGHT * lines as f32 + GAP + BUTTONS_LEAD + BUTTON_HEIGHT;
    let top = body.top + ((body.bottom - body.top - height) / 2.0).max(0.0);
    let centred = |width: f32, from: f32, height: f32| {
        let left = body.left + (across - width) / 2.0;
        LogicalRect { left, top: from, right: left + width, bottom: from + height }
    };
    let glyph = centred(GLYPH, top, GLYPH);
    let title_top = glyph.bottom + GAP;
    let title = LogicalRect { left: body.left + SIDE, right: body.right - SIDE, top: title_top, bottom: title_top + TITLE_HEIGHT };
    let first = title.bottom + GAP;
    let lines = (0..lines).map(|line| LogicalRect { top: first + LINE_HEIGHT * line as f32, bottom: first + LINE_HEIGHT * (line + 1) as f32, ..title }).collect::<Vec<_>>();
    let buttons_top = first + LINE_HEIGHT * lines.len() as f32 + GAP + BUTTONS_LEAD;
    let row = centred(widths.0 + BUTTON_GAP + widths.1, buttons_top, BUTTON_HEIGHT);
    let open = LogicalRect { right: row.left + widths.0, ..row };
    let show = LogicalRect { left: open.right + BUTTON_GAP, ..row };
    Block { glyph, title, lines, open, show }
}

impl EditorView {
    /// Draw the window in place of the editor, `size` across: the title bar,
    /// its hairline and the block.
    pub(in crate::ui::snap_editor) fn draw_cannot_edit(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        size: LogicalSize,
    ) -> Result<(), RenderError> {
        let title = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: EDITOR_CAPTION_HEIGHT };
        self.draw_caption(context, (palette, style, catalog), title)?;
        let scale = context.dpi_scale();
        let rule = LogicalRect { top: scale.snap(title.bottom), bottom: scale.snap(title.bottom) + scale.device_pixel(), ..title };
        context.fill_rect(rule, rule_ink(palette, style))?;
        let body = LogicalRect { top: rule.bottom, bottom: size.height, ..title };
        if style == BarStyle::Console {
            context.fill_dots(body, (LogicalPoint { x: 3.0, y: body.top + 3.0 }, 8.0, 1.0), palette.texture_dot)?;
        }
        let words = catalog.text(VIDEO_CANT_BODY);
        let lines = wrap(&|line: &str| context.measure_text(line, TextStyle::Caption).width, words, BODY_WIDTH);
        let widths = (button_width(context, catalog.text(SNAP_OPEN), false), button_width(context, catalog.text(SNAP_SHOW_IN_FOLDER), false));
        let block = block_in(body, lines.len(), widths);
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        context.stroke_glyph(&WARNING, centred_box(block.glyph, GLYPH), palette.text_tertiary, finish)?;
        context.draw_text(catalog.text(VIDEO_CANT_TITLE), TextStyle::BodyStrong, block.title, palette.text_primary, TextAlignment::Center)?;
        for (place, line) in block.lines.iter().zip(&lines) {
            context.draw_text(line, TextStyle::Caption, *place, palette.text_secondary, TextAlignment::Center)?;
        }
        let acts = [
            (block.open, SNAP_OPEN, ButtonKind::Accent, CannotEditAct::Open),
            (block.show, SNAP_SHOW_IN_FOLDER, ButtonKind::Plain, CannotEditAct::ShowInFolder),
        ];
        for (bounds, label, kind, act) in acts {
            let target = EditorTarget::CannotEdit(act);
            let (hovered, pressed) = self.is_hot(target);
            draw_button(context, palette, style, bounds, catalog.text(label), kind, ButtonState { hovered, pressed, ..ButtonState::default() })?;
            self.hits.push((bounds, target));
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CannotEditAct, block_in};
    use crate::config::{BarStyle, EditorState};
    use crate::locale::{Catalog, offered_languages};
    use crate::render::theme::Palette;
    use crate::render::{LogicalRect, LogicalSize, RenderDevice};
    use crate::ui::snap_editor::{EditorTarget, EditorView};

    #[test]
    fn the_block_is_centred_in_the_body_and_its_buttons_sit_side_by_side_under_the_words() {
        let body = LogicalRect { left: 0.0, top: 41.0, right: 720.0, bottom: 420.0 };
        let block = block_in(body, 2, (50.0, 110.0));
        let middle = |rect: LogicalRect| (rect.left + rect.right) / 2.0;
        assert_eq!((middle(block.glyph), middle(block.title), middle(block.lines[0])), (360.0, 360.0, 360.0));
        assert_eq!(block.lines.len(), 2);
        let (top, bottom) = (block.glyph.top - body.top, body.bottom - block.open.bottom);
        assert!((top - bottom).abs() <= 1.0, "centred on height: {top} above, {bottom} below");
        assert_eq!(block.show.left - block.open.right, 8.0);
        assert_eq!((block.open.width(), block.show.width()), (50.0, 110.0));
        assert_eq!(middle(LogicalRect { left: block.open.left, right: block.show.right, ..block.open }), 360.0);
        assert!(block.lines[1].bottom + 12.0 + 8.0 <= block.open.top + 0.1, "the buttons clear the last line");
    }

    #[test]
    fn the_window_draws_in_both_languages_and_styles_with_only_its_two_buttons_answering() {
        let device = RenderDevice::new().expect("a render device");
        let size = LogicalSize { width: 720.0, height: 420.0 };
        for tag in offered_languages() {
            for style in [BarStyle::Premium, BarStyle::Console] {
                let catalog = Catalog::bundled(tag).expect("bundled");
                let mut view = EditorView::restored_cannot_edit(&EditorState::default(), 96);
                let drawn = device.draw_pixels(720, 96, |context| {
                    view.draw_cannot_edit(context, (&Palette::CORRIDOR, style, catalog), size)
                });
                drawn.expect("drawn");
                let acts: Vec<EditorTarget> = view.hits.iter().map(|(_, target)| *target).filter(|target| matches!(target, EditorTarget::CannotEdit(_))).collect();
                assert_eq!(acts, [EditorTarget::CannotEdit(CannotEditAct::Open), EditorTarget::CannotEdit(CannotEditAct::ShowInFolder)], "{tag} {style:?}");
                let editor_parts = view.hits.iter().filter(|(_, target)| matches!(target, EditorTarget::Tool(_) | EditorTarget::Done | EditorTarget::Undo)).count();
                assert_eq!(editor_parts, 0, "{tag} {style:?}: nothing of the editor answers");
            }
        }
    }
}
