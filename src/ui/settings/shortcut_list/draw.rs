//! Drawing the list's own pieces: the intro, the search field with Find by
//! keys and the filter, the note that says what a pressed chord found, the
//! small label before a group's fixed keys, and the line that stands for an
//! empty list. Each records what answers input where it draws.

// -- Crate Imports --
use super::layout::{ListBlock, Tools};
use super::state::{Filter, Find};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, FieldLook, SegmentedLook, draw_focus_ring, draw_segmented, draw_text_field};
use crate::ui::glyphs::{glyph_edit, glyph_set, glyph_settings};
use crate::ui::settings::SettingsView;
use crate::ui::settings::content_draw::shifted;
use crate::ui::settings::copy;
use crate::ui::settings::row_controls::RowButton;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::target::Target;

/// The glass in the field, and the room it keeps before the words.
const GLASS_ROOM: f32 = 28.0;

impl SettingsView {
    /// Draw one of the list's own pieces, moved down by `by`.
    pub(in crate::ui) fn draw_shortcut_block(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        block: &ListBlock,
        by: f32,
    ) -> Result<(), RenderError> {
        match block {
            ListBlock::Intro { bounds, lines } => {
                for (index, line) in lines.iter().enumerate() {
                    let top = bounds.top + by + index as f32 * 16.0;
                    let line_box = LogicalRect { top, bottom: top + 16.0, ..*bounds };
                    context.draw_text(line, TextStyle::Caption, line_box, palette.text_secondary, TextAlignment::Leading)?;
                }
                Ok(())
            }
            ListBlock::Tools(tools) => self.draw_tools(context, palette, tools, by),
            ListBlock::Note { bounds, text, detail, clear } => {
                let bounds = shifted(*bounds, by);
                context.fill_shape(&self.plate(bounds, 6.0), Fill::Solid(palette.surface_control))?;
                let words = LogicalRect { left: bounds.left + 12.0, right: clear.left - 8.0, ..bounds };
                let said = detail.as_ref().map_or_else(|| text.clone(), |detail| format!("{text} {detail}"));
                context.draw_text(&said, TextStyle::Caption, words, palette.text_primary, TextAlignment::Leading)?;
                let action = shifted(*clear, by);
                let label = self.catalog.text(copy::CLEAR);
                self.draw_text_action(context, palette, action, label, Target::Button(RowId::ShortcutClear))
            }
            ListBlock::Sub { bounds, text } => {
                let bounds = shifted(*bounds, by);
                let scale = context.dpi_scale();
                let rule = LogicalRect {
                    top: scale.snap(bounds.top),
                    bottom: scale.snap(bounds.top) + scale.device_pixel(),
                    left: bounds.left + 16.0,
                    right: bounds.right - 16.0,
                };
                context.fill_rect(rule, palette.stroke_subtle)?;
                let words = LogicalRect { left: bounds.left + 16.0, ..bounds };
                let shown = match self.style {
                    BarStyle::Console => text.to_uppercase(),
                    BarStyle::Premium => text.clone(),
                };
                context.draw_text(&shown, TextStyle::CaptionStrong, words, palette.text_tertiary, TextAlignment::Leading)
            }
            ListBlock::Empty { bounds, title, detail, clear } => {
                let bounds = shifted(*bounds, by);
                let line = LogicalRect { top: bounds.top + 24.0, bottom: bounds.top + 44.0, ..bounds };
                context.draw_text(title, TextStyle::Body, line, palette.text_primary, TextAlignment::Leading)?;
                if let Some(detail) = detail {
                    let note = LogicalRect { top: line.bottom + 4.0, bottom: line.bottom + 20.0, ..bounds };
                    context.draw_text(detail, TextStyle::Caption, note, palette.text_secondary, TextAlignment::Leading)?;
                }
                match clear {
                    Some(button) => {
                        let label = self.catalog.text(copy::CLEAR);
                        let style = RowButton { label, target: Target::Button(RowId::ShortcutClear), kind: ButtonKind::Plain, disabled: false };
                        self.draw_row_button(context, palette, shifted(*button, by), style)
                    }
                    None => Ok(()),
                }
            }
        }
    }

    fn draw_tools(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        tools: &Tools,
        by: f32,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let state = self.model.shortcuts.view.clone();
        let listening = state.find == Find::Listening;
        let editing = self.field.as_ref().filter(|field| field.row == Some(RowId::ShortcutSearch)).map(|field| &field.edit);
        // While the field has the focus the button gives its room to it.
        let focused = editing.is_some() && !listening;
        let field = shifted(if focused { LogicalRect { right: tools.find.right, ..tools.field } } else { tools.field }, by);
        let prompt = catalog.text(if state.unread { copy::SHORTCUT_UNREAD } else { copy::SHORTCUT_LISTENING });
        let placeholder = if focused { copy::SHORTCUT_SEARCH_FOCUSED } else { copy::SHORTCUT_SEARCH_PLACEHOLDER };
        let look = FieldLook {
            text: if listening { prompt } else { &state.query },
            placeholder: catalog.text(placeholder),
            editing: editing.filter(|_| !listening),
            refused: false,
            disabled: false,
            lead: GLASS_ROOM - 8.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() && !listening {
            self.caret = caret;
        }
        if listening {
            context.outline_shape(&self.plate(field, 6.0), palette.accent)?;
        }
        let glass = LogicalRect { left: field.left + 8.0, top: field.top + 8.0, right: field.left + 24.0, bottom: field.top + 24.0 };
        context.stroke_glyph(&glyph_set::SEARCH, glass, palette.text_secondary, self.finish())?;
        if !listening {
            self.field_hit(context, palette, field, RowId::ShortcutSearch, false)?;
        }
        if let Some(clear) = tools.clear {
            let clear = shifted(clear, by);
            let target = Target::Button(RowId::ShortcutClear);
            if self.hover == Some(target) {
                context.fill_shape(&self.plate(clear, 4.0), Fill::Solid(palette.plate_hover))?;
            }
            let mark = LogicalRect { left: clear.left + 4.0, top: clear.top + 4.0, right: clear.right - 4.0, bottom: clear.bottom - 4.0 };
            context.stroke_glyph(&glyph_edit::CLOSE, mark, palette.text_tertiary, self.finish())?;
            self.hits.push((clear, target));
        }
        if !focused {
            self.draw_find_button(context, palette, shifted(tools.find, by), listening)?;
        }
        let labels: Vec<&str> = copy::SHORTCUT_FILTERS.iter().map(|key| catalog.text(*key)).collect();
        let hovered = match self.hover {
            Some(Target::Segment(RowId::ShortcutFilter, index)) => Some(index),
            _ => None,
        };
        let look = SegmentedLook { labels: &labels, chosen: Some(filter_index(state.filter)), hovered, disabled: false };
        let boxes = draw_segmented(context, palette, self.style, shifted(tools.filter, by), &look)?;
        for (index, option) in boxes.iter().enumerate() {
            let target = Target::Segment(RowId::ShortcutFilter, index);
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, *option, 4.0)?;
            }
            self.hits.push((*option, target));
        }
        Ok(())
    }

    /// Find by keys: a button with a keyboard before its words, lit while it
    /// waits for the chord.
    fn draw_find_button(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        listening: bool,
    ) -> Result<(), RenderError> {
        let style = RowButton { label: "", target: Target::Button(RowId::ShortcutFind), kind: ButtonKind::Plain, disabled: false };
        self.draw_row_button(context, palette, bounds, style)?;
        if listening {
            context.outline_shape(&self.plate(bounds, 6.0), palette.accent)?;
        }
        let glyph = LogicalRect { left: bounds.left + 10.0, top: bounds.top + 8.0, right: bounds.left + 26.0, bottom: bounds.top + 24.0 };
        context.stroke_glyph(&glyph_settings::KEYBOARD, glyph, palette.text_primary, self.finish())?;
        let words = LogicalRect { left: glyph.right + 4.0, right: bounds.right - 8.0, ..bounds };
        let label = self.catalog.text(copy::SHORTCUT_FIND_BY_KEYS);
        context.draw_text(label, TextStyle::Caption, words, palette.text_primary, TextAlignment::Leading)
    }
}

/// The filter's place among the segments.
fn filter_index(filter: Filter) -> usize {
    Filter::ALL.iter().position(|each| *each == filter).unwrap_or(0)
}
