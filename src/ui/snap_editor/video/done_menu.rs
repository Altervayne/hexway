//! Done's menu over a video: Keep both (the default, checked), Replace with
//! its line, or the reason it is off once the recording changed on disk,
//! then under a hairline Save as.... Each item is a title over a line of
//! words; the menu hangs under Done's button as a still's does.

// -- Crate Imports --
use crate::config::{BarStyle, EditorDone};
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment, TextStyle};
use crate::ui::controls::control_plate;
use crate::ui::copy::{EDITOR_KEEP_BOTH, EDITOR_SAVE_AS, VIDEO_KEEP_BOTH_HINT, VIDEO_REPLACE, VIDEO_REPLACE_HINT, VIDEO_REPLACE_OFF, VIDEO_SAVE_AS_HINT};
use crate::ui::glyphs::glyph_edit::CHECK;
use crate::ui::snap_editor::EditorView;
use crate::ui::snap_editor::done_button::{ActionBoxes, CHECK_COLUMN, ITEM_GAP, ITEM_HEIGHT, ITEM_SIDE, MENU_OFF, MENU_PADDING};
use crate::ui::snap_editor::target::EditorTarget;

/// The room a hairline takes between two items: 4, itself, 4; and how far in
/// from the plate's sides it runs.
const SEPARATOR_ROOM: f32 = 9.0;
const SEPARATOR_INSET: f32 = 6.0;

/// The menu's plate and each item's box, top to bottom, with the hairline
/// between Replace and Save as....
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoDoneMenu {
    pub bounds: LogicalRect,
    pub keep_both: LogicalRect,
    pub replace: LogicalRect,
    pub separator: LogicalRect,
    pub save_as: LogicalRect,
}

/// The menu under Done's button, its right edge on the button's, wide enough
/// for lines `widest` across.
pub fn video_done_menu(boxes: &ActionBoxes, widest: f32) -> VideoDoneMenu {
    let right = boxes.chevron.map_or(boxes.done.right, |chevron| chevron.right);
    let width = MENU_PADDING * 2.0 + ITEM_SIDE * 2.0 + CHECK_COLUMN + ITEM_GAP + widest.ceil();
    let top = boxes.done.bottom + MENU_OFF;
    let bounds = LogicalRect { left: right - width, top, right, bottom: top + MENU_PADDING * 2.0 + ITEM_HEIGHT * 3.0 + SEPARATOR_ROOM };
    let item = |from: f32| LogicalRect { left: bounds.left + MENU_PADDING, top: from, right: bounds.right - MENU_PADDING, bottom: from + ITEM_HEIGHT };
    let (keep_both, replace) = (item(top + MENU_PADDING), item(top + MENU_PADDING + ITEM_HEIGHT));
    let line = replace.bottom + (SEPARATOR_ROOM - 1.0) / 2.0;
    let separator = LogicalRect { left: bounds.left + SEPARATOR_INSET, top: line, right: bounds.right - SEPARATOR_INSET, bottom: line + 1.0 };
    let save_as = item(replace.bottom + SEPARATOR_ROOM);
    VideoDoneMenu { bounds, keep_both, replace, separator, save_as }
}

impl EditorView {
    /// Draw Done's menu of a video under its button, when open, recording
    /// each item that is on.
    pub(in crate::ui::snap_editor) fn draw_video_done_menu(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        boxes: &ActionBoxes,
    ) -> Result<(), RenderError> {
        let Some(offered) = self.video.as_ref().map(|video| video.replace_offered) else {
            return Ok(());
        };
        if !self.menu_open || boxes.chevron.is_none() {
            return Ok(());
        }
        let replace_hint = if offered { VIDEO_REPLACE_HINT } else { VIDEO_REPLACE_OFF };
        let width = |key: TextKey, text_style| context.measure_text(catalog.text(key), text_style).width;
        let widest = [EDITOR_KEEP_BOTH, VIDEO_REPLACE, EDITOR_SAVE_AS]
            .into_iter()
            .map(|title| width(title, TextStyle::Body))
            .chain([VIDEO_KEEP_BOTH_HINT, replace_hint, VIDEO_SAVE_AS_HINT].into_iter().map(|hint| width(hint, TextStyle::Caption)))
            .fold(0.0, f32::max);
        let menu = video_done_menu(boxes, widest);
        let plate = match style {
            BarStyle::Premium => Shape::RoundedRect { bounds: menu.bounds, radius: 8.0 },
            BarStyle::Console => Shape::Chamfer { bounds: menu.bounds, cut: 8.0 },
        };
        let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 4.0 }, blur: 16.0, color: palette.shadow_key };
        context.draw_shadow(&[plate], shadow)?;
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&plate, palette.stroke_strong)?;
        context.fill_rect(menu.separator, palette.stroke_subtle)?;
        self.hits.push((menu.bounds, EditorTarget::DoneNote));
        let items = [
            (menu.keep_both, (EDITOR_KEEP_BOTH, VIDEO_KEEP_BOTH_HINT), EditorTarget::DoneChoice(EditorDone::Both), true),
            (menu.replace, (VIDEO_REPLACE, replace_hint), EditorTarget::DoneChoice(EditorDone::Replace), offered),
            (menu.save_as, (EDITOR_SAVE_AS, VIDEO_SAVE_AS_HINT), EditorTarget::DoneSaveAs, true),
        ];
        for (item, (title, hint), target, on) in items {
            if on && self.is_hot(target).0 {
                context.fill_shape(&control_plate(style, item, 4.0), Fill::Solid(palette.surface_control))?;
            }
            if target == EditorTarget::DoneChoice(self.done) && on {
                let check = LogicalRect { left: item.left + ITEM_SIDE, top: item.top + 6.0, right: item.left + ITEM_SIDE + CHECK_COLUMN, bottom: item.top + 6.0 + CHECK_COLUMN };
                context.stroke_glyph(&CHECK, check, palette.accent, GlyphFinish::Round)?;
            }
            let text = LogicalRect { left: item.left + ITEM_SIDE + CHECK_COLUMN + ITEM_GAP, right: item.right - ITEM_SIDE, ..item };
            let (title_ink, hint_ink) = if on { (palette.text_primary, palette.text_tertiary) } else { (palette.text_disabled, palette.text_tertiary) };
            context.draw_text(catalog.text(title), TextStyle::Body, LogicalRect { top: item.top + 6.0, bottom: item.top + 26.0, ..text }, title_ink, TextAlignment::Leading)?;
            context.draw_text(catalog.text(hint), TextStyle::Caption, LogicalRect { top: item.top + 26.0, bottom: item.top + 42.0, ..text }, hint_ink, TextAlignment::Leading)?;
            if on {
                self.hits.push((item, target));
            }
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::video_done_menu;
    use crate::render::LogicalRect;
    use crate::ui::snap_editor::done_button::{ActionWords, action_boxes};

    #[test]
    fn the_menu_stacks_three_items_of_48_with_a_hairline_before_save_as() {
        let strip = LogicalRect { left: 0.0, top: 40.0, right: 1000.0, bottom: 84.0 };
        let boxes = action_boxes(strip, &ActionWords { copy: 30.0, save_as: 70.0, done: 34.0 }, true);
        let menu = video_done_menu(&boxes, 280.0);
        assert_eq!(menu.bounds.right, boxes.chevron.expect("split").right);
        assert_eq!(menu.bounds.top, boxes.done.bottom + 2.0);
        assert_eq!((menu.keep_both.height(), menu.replace.height(), menu.save_as.height()), (48.0, 48.0, 48.0));
        assert_eq!(menu.replace.top, menu.keep_both.bottom);
        assert_eq!(menu.save_as.top, menu.replace.bottom + 9.0, "the hairline's 9 between");
        assert_eq!(menu.separator.top, menu.replace.bottom + 4.0);
        assert_eq!(menu.separator.height(), 1.0);
        assert_eq!(menu.bounds.bottom, menu.save_as.bottom + 4.0, "the plate's padding under the last item");
    }
}
