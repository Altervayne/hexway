//! What the list adds to a settings row: the state line under its help, the
//! tag after its label, and a fixed key's keycaps standing where a
//! rebindable shortcut has its chord well.

// -- Crate Imports --
use super::entry::{chords_of as chords_of_line, line_of};
use super::keys::{Chord, chord_words};
use super::pointer_words::{pointer_of, pointer_parts};
use super::status::{STATUS_INSET, STATUS_LINE, Tone};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Glyph, GlyphStep, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ChipLook, chip_chord, chord_width, draw_keycap, keycap_width};
use crate::ui::glyphs::glyph_edit;
use crate::ui::settings::SettingsView;
use crate::ui::settings::control_size::ControlSize;
use crate::ui::settings::copy;
use crate::ui::settings::layout::RowLayout;
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::{Control, RowSpec};
use crate::ui::settings::target::Target;

use GlyphStep::{Close, Line, Move};

/// Between a shortcut's keycaps, and around the word between alternatives.
const KEY_GAP: f32 = 4.0;
const OR_GAP: f32 = 8.0;
const KEYCAP_HEIGHT: f32 = 16.0;

/// The triangle that marks a warning, on the 20-unit canvas of the others.
const WARNING: Glyph = Glyph {
    canvas: 20.0,
    steps: &[Move(10.0, 3.5), Line(17.5, 16.0), Line(2.5, 16.0), Close, Move(10.0, 8.5), Line(10.0, 12.0), Move(10.0, 14.0), Line(10.0, 14.2)],
    parts: &[],
};

impl SettingsView {
    /// The state line of `row` from `top`, after its help. Returns where the
    /// next thing goes.
    pub(in crate::ui) fn draw_state_lines(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        (label_box, top): (LogicalRect, f32),
    ) -> Result<f32, RenderError> {
        let Some(status) = row.text.status.as_ref().filter(|status| !status.lines.is_empty()) else {
            return Ok(top);
        };
        let ink = match status.tone {
            Tone::Reason | Tone::Link => palette.text_secondary,
            Tone::Warning => palette.accent,
            Tone::Critical => palette.status_critical,
        };
        let mut line_top = top + 4.0;
        if status.tone == Tone::Link {
            let action = LogicalRect { top: line_top - 2.0, bottom: line_top + STATUS_LINE + 2.0, ..label_box };
            let target = Target::Link(row.spec.id, Page::Keyboard);
            self.draw_text_action(context, palette, action, &status.text, target)?;
            return Ok(line_top + STATUS_LINE);
        }
        for (index, line) in status.lines.iter().enumerate() {
            let line_box = LogicalRect { top: line_top, bottom: line_top + STATUS_LINE, ..label_box };
            if index == 0 {
                let mark = LogicalRect { right: line_box.left + 16.0, ..line_box };
                match status.tone {
                    Tone::Reason => self.draw_reason_mark(context, palette, mark)?,
                    Tone::Warning => context.stroke_glyph(&WARNING, mark, ink, self.finish())?,
                    Tone::Critical => context.stroke_glyph(&glyph_edit::CLOSE, mark, ink, self.finish())?,
                    Tone::Link => {}
                }
            }
            let words = LogicalRect { left: line_box.left + STATUS_INSET, ..line_box };
            context.draw_text(line, TextStyle::Caption, words, ink, TextAlignment::Leading)?;
            line_top += STATUS_LINE;
        }
        Ok(line_top)
    }

    /// The tag after `row`'s label, if its state has one.
    pub(in crate::ui) fn draw_state_badge(
        &self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        label_box: LogicalRect,
    ) -> Result<(), RenderError> {
        let Some(badge) = row.text.status.as_ref().and_then(|status| status.badge.as_ref()) else {
            return Ok(());
        };
        let label_width = context.measure_text(&row.text.label, TextStyle::Body).width.ceil();
        let text_width = context.measure_text(&badge.text, TextStyle::Caption).width.ceil();
        let left = label_box.left + label_width + 8.0;
        let plate = LogicalRect { left, top: label_box.top + 2.0, right: left + text_width + 12.0, bottom: label_box.top + 18.0 };
        let (outline, ink) =
            if badge.critical { (palette.status_critical, palette.status_critical) } else { (palette.stroke_strong, palette.text_secondary) };
        context.outline_shape(&self.plate(plate, 3.0), outline)?;
        context.draw_text(&badge.text, TextStyle::Caption, plate, ink, TextAlignment::Center)
    }

    /// A fixed key's keycaps in `bounds`; `false` for any other control.
    pub(in crate::ui) fn draw_shortcut_control(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<bool, RenderError> {
        if row.spec.control != Control::Keys {
            return Ok(false);
        }
        let catalog = self.catalog;
        let center = (bounds.top + bounds.bottom) / 2.0;
        if let Some((_, line)) = line_of(&self.model, row.spec.id)
            && let Some(gesture) = pointer_of(line)
        {
            let parts = pointer_parts(gesture, catalog);
            chip_chord(context, (palette, self.style), &parts, (bounds.left, center), ChipLook::LIST)?;
            return Ok(true);
        }
        let mut left = bounds.left;
        for (index, chord) in chords_of(&self.model, row.spec.id).iter().enumerate() {
            if index > 0 {
                let word = catalog.text(copy::SHORTCUT_OR);
                let width = context.measure_text(word, TextStyle::Caption).width.ceil();
                let room = LogicalRect { left: left + OR_GAP, right: left + OR_GAP + width, top: center - 8.0, bottom: center + 8.0 };
                context.draw_text(word, TextStyle::Caption, room, palette.text_secondary, TextAlignment::Leading)?;
                left += OR_GAP * 2.0 + width;
            }
            for word in chord_words(chord, catalog) {
                left = draw_keycap(context, palette, self.style, &word, left, center, false)?.right + KEY_GAP;
            }
            left -= KEY_GAP;
        }
        Ok(true)
    }
}

/// The chords a fixed key's row shows.
fn chords_of(model: &SettingsModel, id: crate::ui::settings::rows::RowId) -> Vec<Chord> {
    match line_of(model, id) {
        Some((_, line)) if line.target().is_none() => chords_of_line(line),
        _ => Vec::new(),
    }
}

/// The room a fixed key's keycaps take, or `None` for any other control.
pub(in crate::ui) fn keys_control_size(
    model: &SettingsModel,
    spec: RowSpec,
    room: f32,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> Option<ControlSize> {
    if spec.control != Control::Keys {
        return None;
    }
    if let Some((_, line)) = line_of(model, spec.id)
        && let Some(gesture) = pointer_of(line)
    {
        let width = chord_width(&pointer_parts(gesture, catalog), measure).min(room);
        return Some(ControlSize { width, height: KEYCAP_HEIGHT, forced_wide: false });
    }
    let mut width = 0.0;
    for (index, chord) in chords_of(model, spec.id).iter().enumerate() {
        if index > 0 {
            width += OR_GAP * 2.0 + measure(catalog.text(copy::SHORTCUT_OR), TextStyle::Caption).ceil();
        }
        let caps: Vec<f32> = chord_words(chord, catalog).iter().map(|word| keycap_width(measure(word, TextStyle::Label))).collect();
        width += caps.iter().sum::<f32>() + KEY_GAP * caps.len().saturating_sub(1) as f32;
    }
    Some(ControlSize { width: width.min(room), height: KEYCAP_HEIGHT, forced_wide: false })
}
