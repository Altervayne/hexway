//! The pointer on a text field. A field's drawing leaves where each caret
//! stop fell (measured through the text layout, so a cluster of characters
//! drawn as one never splits); a press then puts the caret at the stop
//! nearest the pointer, Shift+press stretches the selection to it, a drag
//! stretches it as the pointer moves, and a second press within the
//! double-click time selects the word under it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::text_edit::TextEdit;
use crate::render::{LogicalPoint, LogicalRect};

/// How far apart two presses can land and still make a double click.
const DOUBLE_CLICK_REACH: f32 = 4.0;

/// Where a field's text was drawn: the box it shows in, and the x of each
/// caret stop from before the first character to after the last.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct FieldLayout {
    pub(in crate::ui) bounds: LogicalRect,
    stops: Vec<f32>,
}

impl FieldLayout {
    /// The layout of text drawn in `bounds` from `origin`, its stops measured
    /// from the text's start.
    pub(in crate::ui) fn new(bounds: LogicalRect, origin: f32, stops: &[f32]) -> FieldLayout {
        FieldLayout {
            bounds,
            stops: stops.iter().map(|stop| origin + stop).collect(),
        }
    }

    /// How far the text was slid left of the box's start, to keep the caret
    /// in view.
    pub(in crate::ui) fn shift(&self) -> f32 {
        self.stops.first().map_or(0.0, |first| self.bounds.left - first)
    }

    /// The x of the caret stop before character `index`, the last stop past
    /// the end.
    pub(in crate::ui) fn stop(&self, index: usize) -> f32 {
        match self.stops.get(index).or(self.stops.last()) {
            Some(stop) => *stop,
            None => self.bounds.left,
        }
    }

    /// The caret stop nearest `x`; of stops drawn at one place, the first.
    pub(in crate::ui) fn caret_at(&self, x: f32) -> usize {
        let mut best = (0, f32::MAX);
        for (index, stop) in self.stops.iter().enumerate() {
            let distance = (stop - x).abs();
            if distance < best.1 {
                best = (index, distance);
            }
        }
        best.0
    }

    /// The character `x` lands on: the last one whose stop is at or before
    /// it.
    pub(in crate::ui) fn character_at(&self, x: f32) -> usize {
        let characters = self.stops.len().saturating_sub(1);
        self.stops[..characters]
            .iter()
            .rposition(|stop| *stop <= x)
            .unwrap_or(0)
    }
}

/// How far a field's text slides left: `kept` from the last frame, moved only
/// as far as brings the caret at `caret` (from the text's start) into `room`,
/// and never so far that space shows past the text's end. The text holds
/// still while the caret moves inside the room, so a click lands where it
/// was aimed and a drag past an edge scrolls by the stops it crosses.
pub(in crate::ui) fn slid(kept: f32, caret: f32, text_width: f32, room: f32) -> f32 {
    let mut shift = kept.clamp(0.0, (text_width - room).max(0.0).ceil());
    if caret - shift > room {
        shift = (caret - room).ceil();
    }
    if caret < shift {
        shift = caret.floor();
    }
    shift.max(0.0)
}

/// A field's pointer: the press under way, the last press, for double
/// clicks, and how far the field's text was slid at the last frame. Where
/// the text was drawn is the field's own, handed in.
#[derive(Clone, Debug)]
pub(in crate::ui) struct TextPointer {
    dragging: bool,
    last_press: Option<(Instant, LogicalPoint)>,
    /// Windows' double-click time.
    double_click: Duration,
    scroll: f32,
}

impl Default for TextPointer {
    fn default() -> TextPointer {
        TextPointer {
            dragging: false,
            last_press: None,
            double_click: Duration::from_millis(500),
            scroll: 0.0,
        }
    }
}

impl TextPointer {
    /// How far the field being typed in was slid at the last frame.
    pub(in crate::ui) fn scroll(&self) -> f32 {
        self.scroll
    }

    /// Keep how far the field was slid this frame, for the next one.
    pub(in crate::ui) fn keep_scroll(&mut self, scroll: f32) {
        self.scroll = scroll;
    }

    /// Follow Windows' double-click time.
    pub(in crate::ui) fn set_double_click(&mut self, double_click: Duration) {
        self.double_click = double_click;
    }

    /// Whether `then` follows `first` closely enough to be the second click
    /// of a double.
    pub(in crate::ui) fn is_double(&self, first: (Instant, LogicalPoint), then: (Instant, LogicalPoint)) -> bool {
        let ((at, place), (now, point)) = (first, then);
        now.saturating_duration_since(at) <= self.double_click
            && (place.x - point.x).abs() <= DOUBLE_CLICK_REACH
            && (place.y - point.y).abs() <= DOUBLE_CLICK_REACH
    }

    /// Whether a press on the field is being dragged across it.
    pub(in crate::ui) fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// A primary press at `point` on text drawn as `layout`: the caret to the
    /// nearest stop, the selection stretched to it with `shift`, or the word
    /// under it on a second press within the double-click time. Reports
    /// whether the field changed.
    pub(in crate::ui) fn press(
        &mut self,
        edit: &mut TextEdit,
        layout: Option<&FieldLayout>,
        point: LogicalPoint,
        shift: bool,
        now: Instant,
    ) -> bool {
        let second = self.last_press.is_some_and(|last| self.is_double(last, (now, point)));
        let Some(layout) = layout else {
            self.last_press = Some((now, point));
            return edit.place_caret(edit.length(), shift);
        };
        if second && !shift {
            self.last_press = None;
            self.dragging = false;
            return edit.select_run_at(layout.character_at(point.x));
        }
        self.last_press = Some((now, point));
        self.dragging = true;
        edit.place_caret(layout.caret_at(point.x), shift)
    }

    /// The pointer moved with the press held: the selection follows it.
    pub(in crate::ui) fn drag(
        &mut self,
        edit: &mut TextEdit,
        layout: Option<&FieldLayout>,
        point: LogicalPoint,
    ) -> bool {
        match (self.dragging, layout) {
            (true, Some(layout)) => edit.place_caret(layout.caret_at(point.x), true),
            _ => false,
        }
    }

    /// The press ended. Reports whether a drag was under way.
    pub(in crate::ui) fn release(&mut self) -> bool {
        std::mem::take(&mut self.dragging)
    }
}
