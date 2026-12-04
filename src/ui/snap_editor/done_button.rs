//! The strip's right end: Copy, Save as... and Done, 8 apart from the strip's
//! right inset. Done is a split button while the capture went to a file: its
//! label acts with the choice remembered, its chevron opens a menu of the two
//! choices, the remembered one checked, each with a line under it. With
//! saving off Done is one plain button that updates the clipboard. Over a video
//! only Done is on the strip, and its menu is the video's (`video::done_menu`).

// -- Crate Imports --
use super::strip::STRIP_INSET;
use super::target::EditorTarget;
use super::EditorView;
use crate::config::{BarStyle, EditorDone};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, ButtonState, centred_box, control_plate, draw_button};
use crate::ui::copy::{
    EDITOR_COPY, EDITOR_DONE, EDITOR_KEEP_BOTH, EDITOR_KEEP_BOTH_HINT, EDITOR_REPLACE, EDITOR_REPLACE_HINT, EDITOR_SAVE_AS,
};
use crate::ui::glyphs::glyph_edit::CHECK;
use crate::ui::glyphs::glyph_tools::CHEVRON_DOWN;

/// The chevron's width, the gap between buttons and the room round a
/// button's word.
const CHEVRON_WIDTH: f32 = 24.0;
const ACTION_GAP: f32 = 8.0;
const PADDING: f32 = 12.0;
const CHEVRON_GLYPH: f32 = 12.0;
/// The menu's room round its items, an item's height, the check's column and
/// the gap after it, and the room either side of an item.
pub(super) const MENU_PADDING: f32 = 4.0;
pub(super) const ITEM_HEIGHT: f32 = 48.0;
pub(super) const CHECK_COLUMN: f32 = 16.0;
pub(super) const ITEM_GAP: f32 = 10.0;
pub(super) const ITEM_SIDE: f32 = 10.0;
pub(super) const MENU_OFF: f32 = 2.0;

/// The widths of the actions' words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActionWords {
    pub copy: f32,
    pub save_as: f32,
    pub done: f32,
}

/// Where the actions sit in the strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActionBoxes {
    pub copy: LogicalRect,
    pub save_as: LogicalRect,
    /// Done's label, or the whole button when it is not split.
    pub done: LogicalRect,
    pub chevron: Option<LogicalRect>,
}

fn button_width(word: f32) -> f32 {
    word.ceil() + PADDING * 2.0
}

/// How wide the three actions are together.
#[cfg(test)]
fn actions_width(words: &ActionWords, split: bool) -> f32 {
    let chevron = if split { CHEVRON_WIDTH } else { 0.0 };
    button_width(words.copy) + ACTION_GAP + button_width(words.save_as) + ACTION_GAP + button_width(words.done) + chevron
}

/// The actions in `strip`, ending at its right inset, centred on its height.
pub fn action_boxes(strip: LogicalRect, words: &ActionWords, split: bool) -> ActionBoxes {
    let middle = (strip.top + strip.bottom) / 2.0;
    let (top, bottom) = (middle - BUTTON_HEIGHT / 2.0, middle + BUTTON_HEIGHT / 2.0);
    let rect = |left: f32, width: f32| LogicalRect { left, top, right: left + width, bottom };
    let end = strip.right - STRIP_INSET;
    let chevron = split.then(|| rect(end - CHEVRON_WIDTH, CHEVRON_WIDTH));
    let done_right = chevron.map_or(end, |chevron| chevron.left);
    let done = rect(done_right - button_width(words.done), button_width(words.done));
    let save_as = rect(done.left - ACTION_GAP - button_width(words.save_as), button_width(words.save_as));
    let copy = rect(save_as.left - ACTION_GAP - button_width(words.copy), button_width(words.copy));
    ActionBoxes { copy, save_as, done, chevron }
}

/// Done's menu: its plate and the box of each choice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoneMenu {
    pub bounds: LogicalRect,
    pub items: [(LogicalRect, EditorDone); 2],
}

/// The menu under Done's button, its right edge on the button's, wide enough
/// for lines `widest` across.
pub fn done_menu(boxes: &ActionBoxes, widest: f32) -> DoneMenu {
    let right = boxes.chevron.map_or(boxes.done.right, |chevron| chevron.right);
    let width = MENU_PADDING * 2.0 + ITEM_SIDE * 2.0 + CHECK_COLUMN + ITEM_GAP + widest.ceil();
    let top = boxes.done.bottom + MENU_OFF;
    let bounds = LogicalRect { left: right - width, top, right, bottom: top + MENU_PADDING * 2.0 + ITEM_HEIGHT * 2.0 };
    let item = |index: f32| LogicalRect {
        left: bounds.left + MENU_PADDING,
        top: top + MENU_PADDING + ITEM_HEIGHT * index,
        right: bounds.right - MENU_PADDING,
        bottom: top + MENU_PADDING + ITEM_HEIGHT * (index + 1.0),
    };
    DoneMenu { bounds, items: [(item(0.0), EditorDone::Replace), (item(1.0), EditorDone::Both)] }
}

impl EditorView {
    /// Whether Done is a split button.
    pub(super) fn is_split(&self) -> bool {
        self.saving
    }

    /// Show an output under way, or its end: the three buttons wait, and
    /// take no press. Whether that changed the view.
    pub fn set_busy(&mut self, busy: bool) -> bool {
        let changed = self.busy != busy;
        self.busy = busy;
        changed
    }

    /// Draw Copy, Save as... and Done in `strip`, recording their places.
    pub(super) fn draw_actions(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        strip: LogicalRect,
    ) -> Result<ActionBoxes, RenderError> {
        let words = self.action_words(context, catalog);
        let boxes = action_boxes(strip, &words, self.is_split());
        let plain = |view: &EditorView, target| {
            let (hovered, pressed) = view.is_hot(target);
            ButtonState { hovered, pressed, disabled: view.busy, ..ButtonState::default() }
        };
        // A video's Save as... is in Done's menu: only Done is on the strip.
        let on_strip = self.video.is_none();
        if on_strip {
            let (copy, save_as) = (plain(self, EditorTarget::Copy), plain(self, EditorTarget::SaveAs));
            draw_button(context, palette, style, boxes.copy, catalog.text(EDITOR_COPY), ButtonKind::Plain, copy)?;
            draw_button(context, palette, style, boxes.save_as, catalog.text(EDITOR_SAVE_AS), ButtonKind::Plain, save_as)?;
        }
        self.draw_done(context, (palette, style, catalog), &boxes)?;
        if self.busy {
            return Ok(boxes);
        }
        if on_strip {
            self.hits.extend([(boxes.copy, EditorTarget::Copy), (boxes.save_as, EditorTarget::SaveAs)]);
        }
        self.hits.push((boxes.done, EditorTarget::Done));
        self.hits.extend(boxes.chevron.map(|chevron| (chevron, EditorTarget::DoneMenu)));
        Ok(boxes)
    }

    fn action_words(&self, context: &RenderContext<'_>, catalog: &Catalog) -> ActionWords {
        let measure = |key, style| context.measure_text(catalog.text(key), style).width;
        ActionWords {
            copy: measure(EDITOR_COPY, TextStyle::Caption),
            save_as: measure(EDITOR_SAVE_AS, TextStyle::Caption),
            done: measure(EDITOR_DONE, TextStyle::CaptionStrong),
        }
    }

    /// The accent plate of Done, whole, and its label and chevron on it; the
    /// half under the pointer takes the hover colour.
    fn draw_done(
        &self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        boxes: &ActionBoxes,
    ) -> Result<(), RenderError> {
        let whole = LogicalRect { right: boxes.chevron.map_or(boxes.done.right, |chevron| chevron.right), ..boxes.done };
        let shape = match style {
            BarStyle::Premium => Shape::RoundedRect { bounds: whole, radius: 6.0 },
            BarStyle::Console => Shape::Rect(whole),
        };
        context.fill_shape(&shape, Fill::Solid(if self.busy { palette.accent_pressed } else { palette.accent }))?;
        let halves = [(boxes.done, EditorTarget::Done)].into_iter().chain(boxes.chevron.map(|chevron| (chevron, EditorTarget::DoneMenu)));
        for (half, target) in halves {
            let (hovered, pressed) = self.is_hot(target);
            let colour = match (pressed, hovered || (target == EditorTarget::DoneMenu && self.menu_open)) {
                _ if self.busy => continue,
                (true, _) => palette.accent_pressed,
                (false, true) => palette.accent_hover,
                _ => continue,
            };
            context.with_clip(half, |context| context.fill_shape(&shape, Fill::Solid(colour)))?;
        }
        context.draw_text(catalog.text(EDITOR_DONE), TextStyle::CaptionStrong, boxes.done, palette.on_accent, TextAlignment::Center)?;
        if let Some(chevron) = boxes.chevron {
            let pixel = context.dpi_scale().device_pixel();
            let rule = LogicalRect { left: chevron.left, right: chevron.left + pixel, top: chevron.top + 1.0, bottom: chevron.bottom - 1.0 };
            context.fill_rect(rule, palette.on_accent.with_alpha(0.45))?;
            let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
            context.stroke_glyph(&CHEVRON_DOWN, centred_box(chevron, CHEVRON_GLYPH), palette.on_accent, finish)?;
        }
        Ok(())
    }

    /// Draw Done's menu under its button, when open, recording its choices.
    pub(super) fn draw_done_menu(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        boxes: &ActionBoxes,
    ) -> Result<(), RenderError> {
        if self.video.is_some() {
            return self.draw_video_done_menu(context, (palette, style, catalog), boxes);
        }
        if !self.menu_open || boxes.chevron.is_none() {
            return Ok(());
        }
        let lines = [
            (EDITOR_REPLACE, EDITOR_REPLACE_HINT, EditorDone::Replace),
            (EDITOR_KEEP_BOTH, EDITOR_KEEP_BOTH_HINT, EditorDone::Both),
        ];
        let widest = lines
            .iter()
            .map(|(title, hint, _)| {
                let width = |key, text_style| context.measure_text(catalog.text(key), text_style).width;
                width(*title, TextStyle::Body).max(width(*hint, TextStyle::Caption))
            })
            .fold(0.0, f32::max);
        let menu = done_menu(boxes, widest);
        let plate = match style {
            BarStyle::Premium => Shape::RoundedRect { bounds: menu.bounds, radius: 8.0 },
            BarStyle::Console => Shape::Chamfer { bounds: menu.bounds, cut: 8.0 },
        };
        let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 4.0 }, blur: 16.0, color: palette.shadow_key };
        context.draw_shadow(&[plate], shadow)?;
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&plate, palette.stroke_strong)?;
        // The plate before its choices: the pointer finds the place recorded
        // last, so each choice answers over the plate.
        self.hits.push((menu.bounds, EditorTarget::DoneNote));
        for ((item, choice), (title, hint, _)) in menu.items.into_iter().zip(lines) {
            let target = EditorTarget::DoneChoice(choice);
            if self.is_hot(target).0 {
                context.fill_shape(&control_plate(style, item, 4.0), Fill::Solid(palette.surface_control))?;
            }
            if choice == self.done {
                let check = LogicalRect { left: item.left + ITEM_SIDE, top: item.top + 6.0, right: item.left + ITEM_SIDE + CHECK_COLUMN, bottom: item.top + 6.0 + CHECK_COLUMN };
                context.stroke_glyph(&CHECK, check, palette.accent, GlyphFinish::Round)?;
            }
            let text = LogicalRect { left: item.left + ITEM_SIDE + CHECK_COLUMN + ITEM_GAP, right: item.right - ITEM_SIDE, ..item };
            let title_box = LogicalRect { top: item.top + 6.0, bottom: item.top + 26.0, ..text };
            let hint_box = LogicalRect { top: item.top + 26.0, bottom: item.top + 42.0, ..text };
            context.draw_text(catalog.text(title), TextStyle::Body, title_box, palette.text_primary, TextAlignment::Leading)?;
            context.draw_text(catalog.text(hint), TextStyle::Caption, hint_box, palette.text_tertiary, TextAlignment::Leading)?;
            self.hits.push((item, target));
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ACTION_GAP, ActionWords, action_boxes, actions_width, done_menu};
    use crate::config::EditorDone;
    use crate::render::LogicalRect;

    const WORDS: ActionWords = ActionWords { copy: 28.0, save_as: 64.0, done: 34.0 };
    const STRIP: LogicalRect = LogicalRect { left: 0.0, top: 40.0, right: 720.0, bottom: 84.0 };

    #[test]
    fn done_is_a_split_button_ending_at_the_right_inset_and_plain_with_saving_off() {
        let split = action_boxes(STRIP, &WORDS, true);
        let chevron = split.chevron.expect("a chevron");
        assert_eq!((chevron.left, chevron.right), (684.0, 708.0), "24 wide, 12 in from the right");
        assert_eq!(split.done.right, chevron.left, "the label and the chevron touch");
        assert_eq!(split.done.width(), 34.0 + 24.0);
        let plain = action_boxes(STRIP, &WORDS, false);
        assert_eq!((plain.chevron, plain.done.right), (None, 708.0));
        assert_eq!(actions_width(&WORDS, true) - actions_width(&WORDS, false), 24.0);
    }

    #[test]
    fn every_tool_s_strip_fits_the_minimum_width_and_the_pen_s_stays_inside_610() {
        use crate::config::EditorTool;
        use crate::ui::snap_editor::strip::{HideStyle, STRIP_INSET, StripWords, left_extent};
        let words = StripWords { line: 24.0, plate: 30.0, solid: 28.0, mosaic: 40.0, not_secure: 96.0, readout: 80.0, apply: 36.0, cancel: 40.0 };
        let required = |tool, hide| left_extent(tool, hide, &words) + ACTION_GAP + actions_width(&WORDS, true) + STRIP_INSET;
        for tool in [
            EditorTool::Select,
            EditorTool::Pen,
            EditorTool::Highlighter,
            EditorTool::Arrow,
            EditorTool::Rectangle,
            EditorTool::Ellipse,
            EditorTool::Text,
            EditorTool::Step,
            EditorTool::Hide,
            EditorTool::Crop,
        ] {
            for hide in [HideStyle::Solid, HideStyle::Mosaic] {
                assert!(required(tool, hide) <= 720.0, "{tool:?} {hide:?}: {}", required(tool, hide));
            }
        }
        assert!(required(EditorTool::Pen, HideStyle::Solid) <= 610.0);
    }

    #[test]
    fn the_buttons_are_28_tall_8_apart_and_centred_on_the_strip() {
        let boxes = action_boxes(STRIP, &WORDS, true);
        for button in [boxes.copy, boxes.save_as, boxes.done] {
            assert_eq!((button.top, button.bottom), (48.0, 76.0));
        }
        assert_eq!(boxes.save_as.left - boxes.copy.right, 8.0);
        assert_eq!(boxes.done.left - boxes.save_as.right, 8.0);
    }

    #[test]
    fn the_menu_stands_under_the_button_on_its_right_edge_with_the_two_choices_one_over_the_other() {
        let boxes = action_boxes(STRIP, &WORDS, true);
        let menu = done_menu(&boxes, 235.0);
        assert_eq!(menu.bounds.right, 708.0);
        assert_eq!(menu.bounds.top, 78.0, "2 under the button");
        assert_eq!(menu.items[0].1, EditorDone::Replace);
        assert_eq!(menu.items[1].1, EditorDone::Both);
        assert_eq!(menu.items[1].0.top, menu.items[0].0.bottom);
        assert!(menu.bounds.left > STRIP.left && menu.bounds.width() >= 235.0 + 16.0 + 10.0);
    }
}
