//! The status bar: the still's size in pixels at the left, and at the right
//! the zoom, out and in cells of 24 round a 52 wide percentage, which opens
//! the zoom menu, and a Fit word; a line after the size has the room up to
//! the zoom. The percentage is the view's zoom: a window
//! opens with the still at 100 percent when it fits its canvas with 24 DIPs
//! round it, else at Fit, which never passes 100.

// -- Crate Imports --
use super::EditorView;
use super::draw::rule_ink;
use super::target::EditorTarget;
use super::tools::MarkNote;
use super::video::{TAIL_LEAD, cuts_line, link_width};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, Fill, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::screen_tools::Document;
use crate::ui::controls::{centred_box, control_plate};
use crate::ui::copy::{EDITOR_FIT, EDITOR_NO_MORE_MARKS, EDITOR_NO_MORE_STEPS, EDITOR_SIZE, VIDEO_CUT_ALL};
use crate::ui::glyphs::editor_glyphs::MINUS;
use crate::ui::glyphs::glyph_edit::PLUS;

const INSET: f32 = 16.0;
/// The room between the still's size and a line after it.
const NOTE_LEAD: f32 = 16.0;
const CELL: f32 = 24.0;
const ZOOM_WIDTH: f32 = 52.0;
const CELL_GLYPH: f32 = 16.0;
const GAP: f32 = 2.0;
const FIT_LEAD: f32 = 4.0;
const FIT_PADDING: f32 = 6.0;

/// Where the zoom's parts sit in the status bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomBoxes {
    pub out: LogicalRect,
    pub level: LogicalRect,
    pub into: LogicalRect,
    pub fit: LogicalRect,
}

/// The zoom's parts in `status`, the Fit word `fit_width` across, ending at
/// the right inset.
pub fn zoom_boxes(status: LogicalRect, fit_width: f32) -> ZoomBoxes {
    let middle = (status.top + status.bottom) / 2.0;
    let rect = |left: f32, width: f32| LogicalRect { left, top: middle - CELL / 2.0, right: left + width, bottom: middle + CELL / 2.0 };
    let fit_box = fit_width.ceil() + FIT_PADDING * 2.0;
    let fit = rect(status.right - INSET - fit_box, fit_box);
    let into = rect(fit.left - FIT_LEAD - GAP - CELL, CELL);
    let level = rect(into.left - GAP - ZOOM_WIDTH, ZOOM_WIDTH);
    let out = rect(level.left - GAP - CELL, CELL);
    ZoomBoxes { out, level, into, fit }
}

impl EditorView {
    /// Say what the last output came to, `failed` or not, after the still's
    /// size; `None` clears it. Whether the view changed.
    pub fn set_outcome(&mut self, outcome: Option<(String, bool)>) -> bool {
        std::mem::replace(&mut self.outcome, outcome.clone()) != outcome
    }

    /// The line after the still's size, and whether it says a failure: a
    /// drag's note, else the last output's outcome.
    fn status_line<'a>(&'a self, catalog: &'a Catalog) -> Option<(&'a str, bool)> {
        match (self.note, &self.outcome) {
            (Some(note), _) => {
                let line = match note {
                    MarkNote::NoMoreMarks => EDITOR_NO_MORE_MARKS,
                    MarkNote::NoMoreSteps => EDITOR_NO_MORE_STEPS,
                    MarkNote::CutAll => VIDEO_CUT_ALL,
                };
                Some((catalog.text(line), true))
            }
            (None, Some((words, failed))) => Some((words.as_str(), *failed)),
            (None, None) => None,
        }
    }

    /// Draw the status bar in `status`, recording the zoom's cells, and say
    /// where they sit.
    pub(super) fn draw_status(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style, catalog): (&Palette, BarStyle, &Catalog),
        (status, document): (LogicalRect, &Document),
    ) -> Result<ZoomBoxes, RenderError> {
        let scale = context.dpi_scale();
        let top = scale.snap(status.top);
        context.fill_rect(LogicalRect { top, bottom: top + scale.device_pixel(), ..status }, rule_ink(palette, style))?;
        // An export's bar is its own: no size, cuts or zoom.
        if self.is_exporting() {
            self.draw_export_bar(context, (palette, style, catalog), status)?;
            return Ok(zoom_boxes(status, 0.0));
        }
        let (across, down) = self.output_size();
        let (width, height) = (across.to_string(), down.to_string());
        let size = catalog.fill(EDITOR_SIZE, [&width, &height]);
        let text = LogicalRect { left: INSET, right: status.right / 2.0, ..status };
        context.draw_text(&size, TextStyle::Caption, text, palette.text_secondary, TextAlignment::Leading)?;
        let fit_word = catalog.text(EDITOR_FIT);
        let fit_width = context.measure_text(fit_word, TextStyle::Caption).width;
        let boxes = zoom_boxes(status, fit_width);
        // Nothing said after a video's size: the cuts made, and what is left.
        let cuts = document.kept().map(|kept| cuts_line(kept, catalog));
        let said = self.status_line(catalog).or_else(|| cuts.as_deref().map(|line| (line, false)));
        let said = said.map(|(words, failed)| (words.to_owned(), failed));
        if let Some((words, failed)) = said {
            let words = words.as_str();
            let left = INSET + context.measure_text(&size, TextStyle::Caption).width.ceil() + NOTE_LEAD;
            // A link after the line (Retry, Show in folder) keeps its own room.
            let tail = self.tail_word(catalog).map(|(act, word)| (act, word, link_width(context, word)));
            let reserved = tail.map_or(0.0, |(_, _, width)| width + TAIL_LEAD);
            let place = LogicalRect { left, right: boxes.out.left - NOTE_LEAD - reserved, ..status };
            let ink = if failed { palette.status_critical } else { palette.text_primary };
            context.with_clip(place, |context| context.draw_text(words, TextStyle::Caption, place, ink, TextAlignment::Leading))?;
            if let Some((act, word, width)) = tail {
                let end = left + context.measure_text(words, TextStyle::Caption).width.ceil().min(place.width());
                self.draw_tail(context, (palette, style), status, (act, word, end + TAIL_LEAD, width))?;
            }
        }
        let cells = [
            (boxes.out, EditorTarget::ZoomOut),
            (boxes.level, EditorTarget::ZoomMenu),
            (boxes.into, EditorTarget::ZoomIn),
            (boxes.fit, EditorTarget::ZoomFit),
        ];
        let mut inks = [palette.text_secondary, palette.text_primary, palette.text_secondary, palette.text_secondary];
        for (index, (cell, target)) in cells.into_iter().enumerate() {
            let (hovered, pressed) = self.is_hot(target);
            if pressed || hovered || (target == EditorTarget::ZoomMenu && self.zoom_menu_open) {
                let fill = if pressed { palette.surface_pressed } else { palette.surface_control };
                context.fill_shape(&control_plate(style, cell, 4.0), Fill::Solid(fill))?;
                inks[index] = palette.text_primary;
            }
            self.hits.push((cell, target));
        }
        let finish = if style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
        context.stroke_glyph(&MINUS, centred_box(boxes.out, CELL_GLYPH), inks[0], finish)?;
        context.stroke_glyph(&PLUS, centred_box(boxes.into, CELL_GLYPH), inks[2], finish)?;
        let percent = format!("{}%", self.zoom.percent());
        context.draw_text(&percent, TextStyle::Caption, boxes.level, inks[1], TextAlignment::Center)?;
        context.draw_text(fit_word, TextStyle::Caption, boxes.fit, inks[3], TextAlignment::Center)?;
        Ok(boxes)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::EditorView;
    use super::super::tools::MarkNote;
    use super::zoom_boxes;
    use crate::config::EditorState;
    use crate::locale::Catalog;
    use crate::render::LogicalRect;

    #[test]
    fn an_outcome_is_said_after_the_size_until_cleared_and_a_drag_note_comes_first() {
        let catalog = Catalog::english();
        let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, true);
        assert_eq!(view.status_line(catalog), None);
        assert!(view.set_outcome(Some(("Copied".to_owned(), false))));
        assert!(!view.set_outcome(Some(("Copied".to_owned(), false))), "the same line changes nothing");
        assert_eq!(view.status_line(catalog), Some(("Copied", false)));
        view.set_outcome(Some(("Not saved: the volume is full".to_owned(), true)));
        assert_eq!(view.status_line(catalog), Some(("Not saved: the volume is full", true)));
        view.note = Some(MarkNote::NoMoreMarks);
        assert!(view.status_line(catalog).is_some_and(|(words, failed)| failed && !words.starts_with("Not saved")));
        view.note = None;
        assert!(view.set_outcome(None) && view.status_line(catalog).is_none());
    }

    #[test]
    fn the_one_time_line_and_the_notes_fit_between_the_size_and_the_zoom_at_the_least_width_in_every_language() {
        use super::{INSET, NOTE_LEAD};
        use crate::locale::offered_languages;
        use crate::render::{RenderDevice, TextStyle};
        use crate::ui::copy::{EDITOR_FIT, EDITOR_INTRODUCED, EDITOR_NO_MORE_MARKS, EDITOR_NO_MORE_STEPS, EDITOR_SIZE, VIDEO_CUT_ALL};
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let width = |text: &str| measure.measure_text(text, TextStyle::Caption).width.ceil();
        let status = LogicalRect { left: 0.0, top: 0.0, right: 720.0, bottom: 32.0 };
        for tag in offered_languages() {
            let catalog = Catalog::bundled(tag).expect("bundled");
            let room = zoom_boxes(status, width(catalog.text(EDITOR_FIT))).out.left - NOTE_LEAD;
            let size = catalog.fill(EDITOR_SIZE, ["20000", "20000"]);
            for line in [EDITOR_INTRODUCED, EDITOR_NO_MORE_MARKS, EDITOR_NO_MORE_STEPS, VIDEO_CUT_ALL] {
                let words = catalog.text(line);
                let end = INSET + width(&size) + NOTE_LEAD + width(words);
                assert!(end <= room, "{tag}: {words:?} ends at {end}, the zoom's room ends at {room}");
            }
        }
    }

    #[test]
    fn a_video_s_cut_line_fits_between_its_size_and_the_zoom_at_the_least_width_in_every_language() {
        use super::{INSET, NOTE_LEAD, cuts_line};
        use crate::locale::offered_languages;
        use crate::render::{RenderDevice, TextStyle};
        use crate::screen_tools::KeptRanges;
        use crate::ui::copy::{EDITOR_FIT, EDITOR_SIZE};
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let width = |text: &str| measure.measure_text(text, TextStyle::Caption).width.ceil();
        let status = LogicalRect { left: 0.0, top: 0.0, right: 720.0, bottom: 32.0 };
        // An hour long with 99 cuts of 20 s: the widest count and times.
        let mut kept = KeptRanges::whole(3_599_990).expect("a recording");
        for index in 0..99 {
            kept = kept.cut(index * 36_000, index * 36_000 + 20_000).expect("a cut");
        }
        for tag in offered_languages() {
            let catalog = Catalog::bundled(tag).expect("bundled");
            let room = zoom_boxes(status, width(catalog.text(EDITOR_FIT))).out.left - NOTE_LEAD;
            let size = catalog.fill(EDITOR_SIZE, ["8000", "8000"]);
            for line in [cuts_line(&kept, catalog), cuts_line(&kept.cut(0, 1_000).expect("a cut"), catalog)] {
                let end = INSET + width(&size) + NOTE_LEAD + width(&line);
                assert!(end <= room, "{tag}: {line:?} ends at {end}, the zoom's room ends at {room}");
            }
        }
    }

    #[test]
    fn the_zoom_cluster_ends_16_in_from_the_right_with_its_cells_of_24_and_52() {
        let status = LogicalRect { left: 0.0, top: 608.0, right: 1000.0, bottom: 640.0 };
        let boxes = zoom_boxes(status, 14.0);
        assert_eq!(boxes.fit.right, 984.0);
        assert_eq!((boxes.out.width(), boxes.level.width(), boxes.into.width()), (24.0, 52.0, 24.0));
        assert_eq!(boxes.level.left - boxes.out.right, 2.0);
        assert_eq!((boxes.out.top, boxes.out.bottom), (612.0, 636.0), "24 tall, centred on the bar");
    }
}
