//! The scroll thumbs of the rail's list and the picker's: where a thumb sits
//! in its track, the scroll a drag to a place asks for, and what a press on
//! the track does. The thumb keeps the grab offset, so it stays under the
//! pointer where it was taken; a press above or below it pages the list by
//! one viewport. The geometry is pure; the state methods read and move the
//! scroll of the list a thumb belongs to. Drawing is in `thumb_draw`.

// -- Crate Imports --
use super::window::ConverterState;

/// The shortest a thumb gets.
pub(super) const THUMB_MINIMUM: f32 = 32.0;
/// A thumb's grip reaches this far left of the drawn thumb.
pub(super) const GRIP_REACH: f32 = 4.0;

/// The list a thumb scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ScrollList {
    Rail,
    Picker,
}

/// What a press on a track does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum TrackPress {
    /// The thumb is taken this far below its top.
    Grab(f32),
    /// The list pages one viewport on, back when false.
    Page(bool),
}

/// A thumb's top (from the track's top) and length in a track `room` tall for
/// a list scrolled `scroll` of `limit`. `None` while the list does not
/// overflow, so there is no thumb to draw or take.
pub(in crate::ui) fn thumb_span(room: f32, scroll: f32, limit: f32) -> Option<(f32, f32)> {
    if limit <= 0.0 || room <= 0.0 {
        return None;
    }
    let length = (room * room / (room + limit)).max(THUMB_MINIMUM).min(room);
    Some(((room - length) * (scroll / limit).clamp(0.0, 1.0), length))
}

/// The scroll that puts a thumb `length` long at `top` from the track's top,
/// clamped to the ends of the list.
pub(in crate::ui) fn dragged_scroll(room: f32, limit: f32, length: f32, top: f32) -> f32 {
    let travel = room - length;
    if travel <= 0.0 {
        return 0.0;
    }
    (top / travel).clamp(0.0, 1.0) * limit
}

/// The scroll a page on from `scroll` reaches, back when `forward` is false.
pub(in crate::ui) fn paged_scroll(scroll: f32, limit: f32, room: f32, forward: bool) -> f32 {
    (scroll + if forward { room } else { -room }).clamp(0.0, limit)
}

/// What a press `y` below the track's top does, the list scrolled `scroll` of
/// `limit` in a track `room` tall. `None` when there is no thumb.
pub(in crate::ui) fn press_on_track(room: f32, scroll: f32, limit: f32, y: f32) -> Option<TrackPress> {
    let (top, length) = thumb_span(room, scroll, limit)?;
    Some(if y < top {
        TrackPress::Page(false)
    } else if y > top + length {
        TrackPress::Page(true)
    } else {
        TrackPress::Grab(y - top)
    })
}

impl ConverterState {
    /// Where `list` is scrolled and how far it goes, as of the last frame;
    /// `None` for a picker that is not open.
    pub(in crate::ui) fn list_extent(&self, list: ScrollList) -> Option<(f32, f32)> {
        match list {
            ScrollList::Rail => Some(self.rail.extent()),
            ScrollList::Picker => self.picker.as_ref().map(|picker| picker.extent()),
        }
    }

    /// Scroll `list` to `scroll`, kept within its ends. The keyboard selection
    /// stays where it is. Reports whether the list moved.
    pub(in crate::ui) fn scroll_list_to(&mut self, list: ScrollList, scroll: f32) -> bool {
        match list {
            ScrollList::Rail => self.rail.scroll_to(scroll),
            ScrollList::Picker => self.picker.as_mut().is_some_and(|picker| picker.scroll_to(scroll)),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TrackPress, dragged_scroll, paged_scroll, press_on_track, thumb_span};

    const ROOM: f32 = 200.0;
    const LIMIT: f32 = 300.0;

    #[test]
    fn a_list_that_does_not_overflow_has_no_thumb_and_takes_no_press() {
        assert_eq!(thumb_span(ROOM, 0.0, 0.0), None);
        assert_eq!(press_on_track(ROOM, 0.0, 0.0, 50.0), None);
    }

    #[test]
    fn the_thumb_is_the_share_in_view_never_shorter_than_the_minimum_and_travels_the_track() {
        let (top, length) = thumb_span(ROOM, 0.0, LIMIT).expect("a thumb");
        assert_eq!((top, length), (0.0, 80.0));
        let (top, length) = thumb_span(ROOM, LIMIT, LIMIT).expect("a thumb");
        assert_eq!(top + length, ROOM, "the foot rests on the track's");
        let (middle, _) = thumb_span(ROOM, LIMIT / 2.0, LIMIT).expect("a thumb");
        assert_eq!(middle, 60.0);
        let (_, long) = thumb_span(ROOM, 0.0, 5000.0).expect("a thumb");
        assert_eq!(long, 32.0);
    }

    #[test]
    fn a_drag_keeps_the_grab_offset_at_the_top_the_middle_and_the_bottom_of_the_thumb() {
        for scroll in [0.0, 100.0, 300.0] {
            let (top, length) = thumb_span(ROOM, scroll, LIMIT).expect("a thumb");
            for grab in [0.0, length / 2.0, length] {
                let pointer = top + grab;
                let asked = dragged_scroll(ROOM, LIMIT, length, pointer - grab);
                assert!((asked - scroll).abs() < 0.001, "grab {grab} at scroll {scroll} did not jump: {asked}");
            }
        }
        let (_, length) = thumb_span(ROOM, 0.0, LIMIT).expect("a thumb");
        let travel = ROOM - length;
        let halfway = dragged_scroll(ROOM, LIMIT, length, travel / 2.0);
        assert_eq!(halfway, LIMIT / 2.0, "the scroll follows the thumb in proportion");
    }

    #[test]
    fn a_drag_is_clamped_at_both_ends() {
        let (_, length) = thumb_span(ROOM, 0.0, LIMIT).expect("a thumb");
        assert_eq!(dragged_scroll(ROOM, LIMIT, length, -500.0), 0.0);
        assert_eq!(dragged_scroll(ROOM, LIMIT, length, 5000.0), LIMIT);
    }

    #[test]
    fn a_press_on_the_track_pages_one_viewport_toward_it_and_stops_at_the_ends() {
        let (top, length) = thumb_span(ROOM, 100.0, LIMIT).expect("a thumb");
        assert_eq!(press_on_track(ROOM, 100.0, LIMIT, top - 1.0), Some(TrackPress::Page(false)));
        assert_eq!(press_on_track(ROOM, 100.0, LIMIT, top + length + 1.0), Some(TrackPress::Page(true)));
        assert_eq!(press_on_track(ROOM, 100.0, LIMIT, top + 10.0), Some(TrackPress::Grab(10.0)));
        assert_eq!(paged_scroll(100.0, LIMIT, ROOM, true), 300.0);
        assert_eq!(paged_scroll(100.0, LIMIT, ROOM, false), 0.0);
        assert_eq!(paged_scroll(0.0, LIMIT, 120.0, true), 120.0, "one viewport exactly");
    }
}
