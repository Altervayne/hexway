//! Drawing the item chosen, larger: its facts, its text in lines, the image
//! in a well, the files under each other or the colour, and at the foot what
//! can be done with it.

// -- Crate Imports --
use super::acts::can_open;
use super::draw::Scene;
use super::layout::{PREVIEW_WELL, rect};
use super::pointer::{Target, takes_plain};
use super::rows::{colour_of, draw_badge, draw_swatch, draw_tag, draw_well, kind_glyph, tag_width};
use super::words::{app_words, hidden_words};
use super::{BoardFile, BoardPanel, BoardPreview, board_preview_key};
use crate::hexboard::{Item, Kind};
use crate::render::{Error as RenderError, Glyph, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, centred_box, control_plate, draw_button, keycap_width, wrap};
use crate::ui::copy::{
    BOARD_COPY, BOARD_DELETE, BOARD_FOLDER, BOARD_MISSING, BOARD_NO_PREVIEW, BOARD_OPEN, BOARD_PASTE, BOARD_PIN, BOARD_PLAIN_TEXT, BOARD_UNPIN,
    KEY_ENTER,
};
use crate::ui::glyphs::board_glyphs::PLAIN_TEXT;
use crate::ui::glyphs::glyph_edit::{EXTERNAL, FOLDER, PIN};
use crate::ui::glyphs::glyph_set::PAGE;
use crate::ui::glyphs::glyph_tools::{BIN, DUPLICATE};
use crate::ui::status::glyph_finish;

const BADGE: f32 = 14.0;
const GLYPH: f32 = 14.0;
const LINE: f32 = 20.0;
/// The most lines of a text shown.
pub(super) const TEXT_LINES: usize = 14;
/// How many spaces apart the stops a tab goes to are, and in a text copied with
/// its formatting, often a table.
const TAB: f32 = 8.0;
const TABLE_TAB: f32 = 12.0;
/// Ends a text that goes on.
const MORE: &str = "...";

/// `line` with the room at its start and at its tabs, which stop each `tab`
/// spaces, held by spaces that do not break, so a table's columns stay under each other.
fn held_room(measure: &dyn Fn(&str) -> f32, line: &str, tab: f32) -> String {
    let space = measure("\u{a0}").max(1.0);
    let mut held = String::with_capacity(line.len());
    for letter in line.trim_end().chars() {
        match letter {
            '\t' => {
                let along = measure(&held) / space;
                let next = ((along / tab).floor() + 1.0) * tab;
                held.extend(std::iter::repeat_n('\u{a0}', (next - along).round().max(1.0) as usize));
            }
            ' ' if held.chars().all(|letter| letter == '\u{a0}') => held.push('\u{a0}'),
            _ => held.push(letter),
        }
    }
    held
}

impl BoardPanel {
    pub(super) fn draw_pane(&self, context: &mut RenderContext<'_>, scene: Scene<'_>) -> Result<(), RenderError> {
        let Some(item) = self.chosen() else {
            return Ok(());
        };
        let (facts, view) = self.layout().facts_and_view();
        self.draw_facts(context, scene, item, scene.at(facts))?;
        let view = scene.at(view);
        context.with_clip(view, |context| self.draw_view(context, scene, item, view))?;
        self.draw_foot(context, scene, item)
    }

    fn draw_facts(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, item: &Item, line: LogicalRect) -> Result<(), RenderError> {
        let mut text = line;
        if let Some(app) = app_words(item) {
            let badge = LogicalRect { left: line.left, right: line.left + BADGE, ..centred_box(line, BADGE) };
            draw_badge(context, scene.palette, self.style, &app, badge)?;
            text.left = badge.right + 8.0;
        }
        context.draw_text(&self.facts_words(item), TextStyle::Caption, text, scene.palette.text_secondary, TextAlignment::Leading)
    }

    fn draw_view(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, item: &Item, view: LogicalRect) -> Result<(), RenderError> {
        let palette = scene.palette;
        let line = |index: usize| rect(view.left, view.top + LINE * index as f32, view.width(), LINE);
        if self.is_blind(item.id) {
            return context.draw_text(&hidden_words(item, self.catalog), TextStyle::Body, line(0), palette.text_secondary, TextAlignment::Leading);
        }
        if matches!(self.chosen_preview(), Some(BoardPreview::Nothing)) && item.kind != Kind::Image {
            return context.draw_text(self.catalog.text(BOARD_NO_PREVIEW), TextStyle::Body, line(0), palette.text_tertiary, TextAlignment::Leading);
        }
        if let Some(colour) = colour_of(item) {
            let swatch = rect(view.left, view.top, 64.0, 40.0);
            draw_swatch(context, (palette, self.style), swatch, colour)?;
            let words = LogicalRect { left: swatch.right + 8.0, right: view.right, ..swatch };
            return context.draw_text(&item.head, TextStyle::BodyStrong, words, palette.text_primary, TextAlignment::Leading);
        }
        match item.kind {
            Kind::Image => {
                let well = rect(view.left, view.top, view.width(), PREVIEW_WELL.height.min(view.height()));
                let key = Some(board_preview_key(item.id));
                draw_well(context, (palette, self.style), well, key, |context, inner| {
                    let words = LogicalRect { top: inner.top + inner.height() / 2.0 + 14.0, bottom: inner.top + inner.height() / 2.0 + 34.0, ..inner };
                    context.stroke_glyph(kind_glyph(Kind::Image), centred_box(inner, 24.0), palette.text_tertiary, glyph_finish(self.style))?;
                    context.draw_text(self.catalog.text(BOARD_NO_PREVIEW), TextStyle::Caption, words, palette.text_tertiary, TextAlignment::Center)
                })
            }
            Kind::Files => {
                let (files, count) = self.files_of(item);
                let room = (view.height() / LINE) as usize;
                let shown = if count > room.min(files.len()) { room.min(files.len() + 1).saturating_sub(1) } else { count };
                for (index, file) in files.iter().take(shown).enumerate() {
                    self.draw_file(context, scene, file, line(index))?;
                }
                if count > shown {
                    let more = format!("+{}", count - shown);
                    context.draw_text(&more, TextStyle::Body, line(shown), palette.text_secondary, TextAlignment::Leading)?;
                }
                Ok(())
            }
            _ => {
                let lines = self.fitted.preview.as_deref().unwrap_or_default();
                lines.iter().enumerate().try_for_each(|(index, text)| self.draw_marked(context, palette, text, line(index), palette.text_primary))
            }
        }
    }

    /// The files of `item` as far as they are known, and how many it has.
    fn files_of(&self, item: &Item) -> (Vec<BoardFile>, usize) {
        match self.chosen_preview() {
            Some(BoardPreview::Files { files, count }) => (files.clone(), *count),
            _ => (item.names.iter().map(|name| BoardFile { name: name.clone(), gone: false }).collect(), item.names.len()),
        }
    }

    fn draw_file(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, file: &BoardFile, line: LogicalRect) -> Result<(), RenderError> {
        let palette = scene.palette;
        let glyph = LogicalRect { left: line.left, right: line.left + GLYPH, ..centred_box(line, GLYPH) };
        context.stroke_glyph(&PAGE, glyph, palette.text_secondary, glyph_finish(self.style))?;
        let mut name = LogicalRect { left: glyph.right + 8.0, ..line };
        if file.gone {
            let words = self.catalog.text(BOARD_MISSING);
            let (width, own) = (tag_width(context, words), context.measure_text(&file.name, TextStyle::Body).width.ceil() + 1.0);
            let left = (name.left + own + 8.0).min(line.right - width);
            let tag = LogicalRect { left, right: left + width, ..line };
            draw_tag(context, palette, words, tag)?;
            name.right = tag.left - 8.0;
        }
        let ink = if file.gone { palette.text_tertiary } else { palette.text_primary };
        self.draw_marked(context, palette, &file.name, name, ink)
    }

    fn draw_foot(&self, context: &mut RenderContext<'_>, scene: Scene<'_>, item: &Item) -> Result<(), RenderError> {
        let layout = self.layout();
        self.draw_keyed(context, scene, scene.at(layout.paste()), (self.catalog.text(BOARD_PASTE), Target::Paste), false)?;
        for ((target, enabled), place) in self.cell_targets(item).into_iter().zip(layout.cells()) {
            let (glyph, words) = match target {
                Target::Open => (&EXTERNAL, BOARD_OPEN),
                Target::Folder => (&FOLDER, BOARD_FOLDER),
                Target::Copy => (&DUPLICATE, BOARD_COPY),
                Target::Pin => (&PIN, if item.pinned { BOARD_UNPIN } else { BOARD_PIN }),
                Target::Delete => (&BIN, BOARD_DELETE),
                _ => (&PLAIN_TEXT, BOARD_PLAIN_TEXT),
            };
            self.draw_cell(context, scene, scene.at(place), (glyph, self.catalog.text(words), target), !enabled)?;
        }
        Ok(())
    }

    /// The cells under the paste button for `item`, and whether each can be
    /// used: a link opens and files are shown in their folder in the place of
    /// the button for the text alone.
    pub(super) fn cell_targets(&self, item: &Item) -> [(Target, bool); 4] {
        let first = match item.kind {
            Kind::Link => (Target::Open, can_open(item)),
            Kind::Files => (Target::Folder, !self.missing.contains(&item.id)),
            kind => (Target::Plain, takes_plain(kind)),
        };
        [first, (Target::Copy, true), (Target::Pin, true), (Target::Delete, true)]
    }

    /// The accent button with the Enter key at its end.
    pub(super) fn draw_keyed(
        &self,
        context: &mut RenderContext<'_>,
        scene: Scene<'_>,
        place: LogicalRect,
        (words, target): (&str, Target),
        disabled: bool,
    ) -> Result<(), RenderError> {
        let state = ButtonState { disabled, ..self.button_state(target) };
        let ink = if disabled { scene.palette.text_disabled } else { scene.palette.on_accent };
        draw_button(context, scene.palette, self.style, place, "", ButtonKind::Accent, state)?;
        let key = self.catalog.text(KEY_ENTER);
        let (width, key_width) = (context.measure_text(words, TextStyle::CaptionStrong).width.ceil(), self.key_width(context));
        let left = (place.left + place.right - width - 8.0 - key_width) / 2.0;
        let text = LogicalRect { left, right: left + width + 1.0, ..place };
        context.draw_text(words, TextStyle::CaptionStrong, text, ink, TextAlignment::Leading)?;
        // A chip in the button's own ink: a raised one would leave a hole in it.
        let cap = LogicalRect { left: left + width + 8.0, right: left + width + 8.0 + key_width, ..centred_box(place, 16.0) };
        context.outline_shape(&control_plate(self.style, cap, 3.0), ink)?;
        context.draw_text(key, TextStyle::Label, cap, ink, TextAlignment::Center)
    }

    /// A smaller button with a glyph before its words.
    fn draw_cell(
        &self,
        context: &mut RenderContext<'_>,
        scene: Scene<'_>,
        place: LogicalRect,
        (glyph, words, target): (&Glyph, &str, Target),
        disabled: bool,
    ) -> Result<(), RenderError> {
        let state = ButtonState { disabled, ..self.button_state(target) };
        draw_button(context, scene.lit, self.style, place, "", ButtonKind::Plain, state)?;
        let ink = if disabled { scene.palette.text_disabled } else { scene.lit.text_primary };
        let width = context.measure_text(words, TextStyle::Caption).width.ceil();
        let left = (place.left + place.right - width - GLYPH - 6.0) / 2.0;
        let mark = LogicalRect { left, right: left + GLYPH, ..centred_box(place, GLYPH) };
        context.stroke_glyph(glyph, mark, ink, glyph_finish(self.style))?;
        let text = LogicalRect { left: mark.right + 6.0, right: place.right, ..place };
        context.draw_text(words, TextStyle::Caption, text, ink, TextAlignment::Leading)
    }

    pub(super) fn button_state(&self, target: Target) -> ButtonState {
        ButtonState { hovered: self.hovered == Some(target), pressed: self.pressed == Some(target), ..ButtonState::default() }
    }

    pub(super) fn key_width(&self, context: &RenderContext<'_>) -> f32 {
        keycap_width(context.measure_text(self.catalog.text(KEY_ENTER), TextStyle::Label).width)
    }

    /// The lines of the text chosen that the preview has room for: the whole
    /// of it once it was read, its start until then.
    pub(super) fn preview_lines(&self, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
        let Some(item) = self.chosen().filter(|item| matches!(item.kind, Kind::Text | Kind::Rich | Kind::Link)) else {
            return Vec::new();
        };
        let (_, view) = self.layout().facts_and_view();
        let most = ((view.height() / LINE) as usize).clamp(1, TEXT_LINES);
        let (start, whole) = match self.chosen_preview() {
            Some(BoardPreview::Text { start, lines }) => (start.as_str(), start.lines().count() >= *lines),
            _ => (item.head.as_str(), true),
        };
        let tab = if item.kind == Kind::Rich { TABLE_TAB } else { TAB };
        let mut lines = Vec::new();
        for line in start.lines() {
            lines.extend(wrap(measure, &held_room(measure, line, tab), view.width()));
            if lines.len() > most {
                break;
            }
        }
        if lines.len() > most || (!whole && lines.len() == most) {
            lines.truncate(most);
            if let Some(last) = lines.last_mut() {
                while !last.is_empty() && measure(&format!("{last}{MORE}")) > view.width() {
                    last.pop();
                }
                last.push_str(MORE);
            }
        }
        lines
    }
}
