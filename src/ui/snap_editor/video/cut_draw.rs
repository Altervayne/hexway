//! The dock's cut controls as drawn: the Mark start and Mark end buttons (a
//! key hint, a label and, while there is room, the time set; the one to press
//! next is outlined in the accent), Cut with the length it takes out once a
//! part is selected, and the Cut pill that floats over the selected range with
//! its key on it. Cut and its pill are the same control: one target, one
//! look. Each part records where it answers; what a press does is the
//! transport's.

// -- Crate Imports --
use super::dock::{CUT_GLYPH, DockBoxes, DockTier, DockWords, PointBoxes};
use super::range::Band;
use super::readout::{empty_time, seconds_text, time_text};
use super::timeline::Timeline;
use super::transport_draw::TransportPart;
use crate::config::BarStyle;
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{control_plate, draw_keycap, keycap_width};
use crate::ui::copy::{
    VIDEO_CUT, VIDEO_CUT_LENGTH, VIDEO_CUT_SECONDS, VIDEO_KEY_CUT, VIDEO_KEY_IN, VIDEO_KEY_OUT, VIDEO_MARK_END, VIDEO_MARK_END_SHORT,
    VIDEO_MARK_START, VIDEO_MARK_START_SHORT,
};
use crate::ui::glyphs::video_glyphs::SCISSORS;
use crate::ui::snap_editor::EditorView;
use crate::ui::snap_editor::target::EditorTarget;

/// The pill's height, how far its top stands above the timeline's, the room
/// round its parts and between them.
const PILL_HEIGHT: f32 = 24.0;
const PILL_LIFT: f32 = 30.0;
const PILL_PADDING: f32 = 8.0;
const PILL_GAP: f32 = 6.0;

/// Cut's word as it reads for a range of `range_ms` (none: no part selected):
/// with the length as a time, and with it in seconds for a narrow window.
pub(super) fn cut_words(catalog: &Catalog, range_ms: Option<u64>) -> (String, String) {
    match range_ms {
        Some(length) => (
            catalog.fill(VIDEO_CUT_LENGTH, [&time_text(length, catalog.decimal())]),
            catalog.fill(VIDEO_CUT_SECONDS, [&seconds_text(length, catalog.decimal())]),
        ),
        None => (catalog.text(VIDEO_CUT).to_owned(), catalog.text(VIDEO_CUT).to_owned()),
    }
}

/// The widths of the row's words, as `measure` gives them: `cut` is Cut's
/// two readings.
pub(super) fn dock_words(measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog, cut: &(String, String)) -> DockWords {
    let labels = |whole: TextKey, short: TextKey| (measure(catalog.text(whole), TextStyle::Caption), measure(catalog.text(short), TextStyle::Caption));
    DockWords {
        time: measure(&time_text(0, catalog.decimal()), TextStyle::Caption),
        key_in: measure(catalog.text(VIDEO_KEY_IN), TextStyle::Label),
        key_out: measure(catalog.text(VIDEO_KEY_OUT), TextStyle::Label),
        label_in: labels(VIDEO_MARK_START, VIDEO_MARK_START_SHORT),
        label_out: labels(VIDEO_MARK_END, VIDEO_MARK_END_SHORT),
        cut: (measure(&cut.0, TextStyle::Caption), measure(&cut.1, TextStyle::Caption)),
    }
}

/// A mark button: what it does, its place, its key, its labels (whole and
/// short), the time it holds and whether it is the next step.
struct Mark<'a> {
    part: TransportPart,
    boxes: &'a PointBoxes,
    key: TextKey,
    labels: (TextKey, TextKey),
    time: Option<u64>,
    next: bool,
}

impl EditorView {
    /// Mark start and Mark end, over the points as they stand.
    pub(super) fn draw_point_buttons(
        &mut self,
        context: &mut RenderContext<'_>,
        parts: (&Palette, BarStyle, &Catalog),
        boxes: &DockBoxes,
        (cut_in, cut_out): (Option<u64>, Option<u64>),
    ) -> Result<(), RenderError> {
        let start = Mark {
            part: TransportPart::MarkStart,
            boxes: &boxes.mark_in,
            key: VIDEO_KEY_IN,
            labels: (VIDEO_MARK_START, VIDEO_MARK_START_SHORT),
            time: cut_in,
            next: cut_in.is_none(),
        };
        let end = Mark {
            part: TransportPart::MarkEnd,
            boxes: &boxes.mark_out,
            key: VIDEO_KEY_OUT,
            labels: (VIDEO_MARK_END, VIDEO_MARK_END_SHORT),
            time: cut_out,
            next: cut_in.is_some() && cut_out.is_none(),
        };
        for mark in [start, end] {
            self.draw_point_button(context, parts, &mark, boxes.tier)?;
        }
        Ok(())
    }

    fn draw_point_button(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        mark: &Mark<'_>,
        tier: DockTier,
    ) -> Result<(), RenderError> {
        let target = EditorTarget::Transport(mark.part);
        let (hovered, pressed) = self.is_hot(target);
        let (whole, plate) = (mark.boxes.whole, control_plate(style, mark.boxes.whole, 6.0));
        let fill = match (pressed, hovered) {
            (true, _) => palette.surface_pressed,
            (false, true) => palette.plate_hover,
            _ => palette.surface_control,
        };
        context.fill_shape(&plate, Fill::Solid(fill))?;
        context.outline_shape(&plate, if mark.next { palette.accent } else { palette.stroke_strong })?;
        let letter = catalog.text(mark.key);
        if tier.blocks() {
            draw_keycap(context, palette, style, letter, mark.boxes.key.left, (whole.top + whole.bottom) / 2.0, false)?;
        } else {
            context.draw_text(letter, TextStyle::Label, mark.boxes.key, palette.text_secondary, TextAlignment::Center)?;
        }
        let label = catalog.text(if tier.whole() { mark.labels.0 } else { mark.labels.1 });
        context.draw_text(label, TextStyle::Caption, mark.boxes.label, palette.text_primary, TextAlignment::Leading)?;
        if let Some(room) = mark.boxes.time {
            let (words, ink) = match mark.time {
                Some(ms) => (time_text(ms, catalog.decimal()), palette.text_secondary),
                None => (empty_time(catalog.decimal()), palette.text_disabled),
            };
            context.draw_text(&words, TextStyle::Caption, room, ink, TextAlignment::Leading)?;
        }
        self.hits.push((whole, target));
        Ok(())
    }

    /// Cut: scissors and its word on a plate, off until a part is selected.
    pub(super) fn draw_cut(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        (bounds, words, tier): (LogicalRect, &(String, String), DockTier),
        ready: bool,
    ) -> Result<(), RenderError> {
        let target = EditorTarget::Transport(TransportPart::Cut);
        let (hovered, pressed) = self.is_hot(target);
        let plate: Shape = control_plate(style, bounds, 6.0);
        let (fill, outline, ink) = match (ready, pressed, hovered) {
            (false, _, _) => (None, palette.stroke_subtle, palette.text_disabled),
            (true, true, _) => (Some(palette.surface_pressed), palette.stroke_strong, palette.text_primary),
            (true, false, true) => (Some(palette.plate_hover), palette.stroke_strong, palette.text_primary),
            (true, false, false) => (Some(palette.surface_control), palette.stroke_strong, palette.text_primary),
        };
        if let Some(fill) = fill {
            context.fill_shape(&plate, Fill::Solid(fill))?;
        }
        context.outline_shape(&plate, outline)?;
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let glyph = LogicalRect { left: bounds.left + 12.0, top: middle - CUT_GLYPH / 2.0, right: bounds.left + 12.0 + CUT_GLYPH, bottom: middle + CUT_GLYPH / 2.0 };
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        context.stroke_glyph(&SCISSORS, glyph, ink, finish)?;
        let word = LogicalRect { left: glyph.right + 6.0, right: bounds.right - 12.0, ..bounds };
        context.draw_text(if tier.whole() { &words.0 } else { &words.1 }, TextStyle::Caption, word, ink, TextAlignment::Leading)?;
        if ready {
            self.hits.push((bounds, target));
        }
        Ok(())
    }

    /// The Cut pill over `band`'s middle: scissors, the word and its key on
    /// the accent, held inside the timeline's width. It answers as Cut does.
    pub(super) fn draw_cut_pill(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        timeline: &Timeline,
        band: Option<Band>,
    ) -> Result<(), RenderError> {
        let Some(band) = band else {
            return Ok(());
        };
        let target = EditorTarget::Transport(TransportPart::Cut);
        let (hovered, pressed) = self.is_hot(target);
        let (word, key) = (catalog.text(VIDEO_CUT), catalog.text(VIDEO_KEY_CUT));
        let word_width = context.measure_text(word, TextStyle::CaptionStrong).width.ceil();
        let key_width = keycap_width(context.measure_text(key, TextStyle::Label).width);
        let width = PILL_PADDING * 2.0 + CUT_GLYPH + PILL_GAP + word_width + PILL_GAP + key_width;
        let centre = (timeline.x_of(band.from) + timeline.x_of(band.to)) / 2.0;
        let left = (centre - width / 2.0).min(timeline.area.right - width).max(timeline.area.left);
        let top = timeline.area.top - PILL_LIFT;
        let pill = LogicalRect { left, top, right: left + width, bottom: top + PILL_HEIGHT };
        let fill = match (pressed, hovered) {
            (true, _) => palette.accent_pressed,
            (false, true) => palette.accent_hover,
            _ => palette.accent,
        };
        context.fill_shape(&control_plate(style, pill, 6.0), Fill::Solid(fill))?;
        let middle = (pill.top + pill.bottom) / 2.0;
        let glyph_left = pill.left + PILL_PADDING;
        let glyph = LogicalRect { left: glyph_left, top: middle - CUT_GLYPH / 2.0, right: glyph_left + CUT_GLYPH, bottom: middle + CUT_GLYPH / 2.0 };
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        context.stroke_glyph(&SCISSORS, glyph, palette.on_accent, finish)?;
        let place = LogicalRect { left: glyph.right + PILL_GAP, right: glyph.right + PILL_GAP + word_width, ..pill };
        context.draw_text(word, TextStyle::CaptionStrong, place, palette.on_accent, TextAlignment::Leading)?;
        draw_keycap(context, palette, style, key, place.right + PILL_GAP, middle, false)?;
        self.hits.push((pill, target));
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{cut_words, dock_words};
    use crate::locale::{Catalog, offered_languages};
    use crate::render::{LogicalRect, RenderDevice, TextStyle};
    use crate::ui::snap_editor::layout::VIDEO_MINIMUM;
    use crate::ui::snap_editor::video::dock::{DockTier, dock_boxes};

    #[test]
    fn cut_reads_its_length_as_a_time_and_as_seconds_in_both_languages() {
        let (english, french) = (Catalog::english(), Catalog::bundled("fr").expect("bundled"));
        assert_eq!(cut_words(english, None), ("Cut".to_owned(), "Cut".to_owned()), "no part selected: the bare word");
        assert_eq!(cut_words(english, Some(4_120)), ("Cut 00:04.12".to_owned(), "Cut 4.12 s".to_owned()));
        assert_eq!(cut_words(french, None), ("Couper".to_owned(), "Couper".to_owned()));
        assert_eq!(cut_words(french, Some(4_120)), ("Couper 00:04,12".to_owned(), "Couper 4,12\u{a0}s".to_owned()), "French keeps the unit beside the number");
    }

    #[test]
    fn at_the_minimum_width_in_every_language_the_labels_are_short_the_times_gone_and_nothing_overlaps() {
        let device = RenderDevice::new().expect("a render device");
        let context = device.text_core().measure_context();
        let measure = |text: &str, style: TextStyle| context.measure_text(text, style).width;
        for tag in offered_languages() {
            let catalog = Catalog::bundled(tag).expect("bundled");
            let words = dock_words(&measure, catalog, &cut_words(catalog, Some(4_120)));
            let dock = LogicalRect { left: 53.0, top: 400.0, right: VIDEO_MINIMUM.width, bottom: 496.0 };
            let boxes = dock_boxes(dock, &words);
            assert_ne!(boxes.tier, DockTier::Whole, "{tag}: the whole labels and times do not fit at the minimum");
            assert!(boxes.mark_in.time.is_none() && boxes.mark_out.time.is_none(), "{tag}: the mark times drop");
            assert_eq!(boxes.mark_in.label.width(), words.label_in.1.ceil(), "{tag}: the short label");
            assert_eq!(boxes.cut.width(), 12.0 * 2.0 + 14.0 + 6.0 + words.cut.1.ceil(), "{tag}: Cut shows the length in seconds");
            let row = [boxes.forward, boxes.mute, boxes.mark_in.whole, boxes.mark_out.whole, boxes.cut];
            for pair in row.windows(2) {
                assert!(pair[0].right <= pair[1].left, "{tag} {:?}: {pair:?}", boxes.tier);
            }
            assert!(boxes.cut.right <= VIDEO_MINIMUM.width - 15.9, "{tag}: inside the window");
        }
    }
}
