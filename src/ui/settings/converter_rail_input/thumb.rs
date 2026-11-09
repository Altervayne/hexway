//! The scroll thumbs of the converter window's lists under the pointer. A press
//! on a thumb takes it where it was grabbed and a drag moves it with the
//! pointer, the list scrolling in proportion, for as long as the button is
//! held; the window holds the mouse capture from the press, so the pointer may
//! leave the window and the release is still delivered. A press on the track
//! above or below a thumb pages the list one viewport toward it. Neither
//! selects a row or moves the keyboard selection.

// -- Crate Imports --
use crate::ui::settings::SettingsView;
use crate::ui::settings::outcome::SettingsOutcome;
use crate::ui::settings::target::Target;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::converter::{
    ConverterTarget, ScrollList, TrackPress, dragged_scroll, paged_scroll, press_on_track, thumb_span,
};

impl SettingsView {
    /// A press at `position` on a thumb or its track; `None` off them.
    pub(in crate::ui) fn converter_thumb_press(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        let Some(Target::Converter(target @ (ConverterTarget::Thumb(list) | ConverterTarget::Track(list)))) =
            self.hit_at(position)
        else {
            return None;
        };
        let track = self.converter_track(list)?;
        let state = self.converter.as_ref()?;
        let (scroll, limit) = state.list_extent(list)?;
        let press = press_on_track(track.height(), scroll, limit, position.y - track.top)?;
        self.fresh = false;
        self.focus_visible = false;
        self.pressed = Some(Target::Converter(target));
        self.converter_settle_press_focus();
        let state = self.converter.as_mut()?;
        match press {
            TrackPress::Grab(offset) => state.thumb_grab = offset,
            TrackPress::Page(forward) => {
                state.scroll_list_to(list, paged_scroll(scroll, limit, track.height(), forward));
                state.hover_stale = true;
            }
        }
        Some(SettingsOutcome::redraw(true))
    }

    /// The pointer moved at `position` while a thumb is held: the list follows.
    /// `None` when no thumb is held.
    pub(in crate::ui) fn converter_thumb_drag(&mut self, position: LogicalPoint) -> Option<SettingsOutcome> {
        let Some(Target::Converter(ConverterTarget::Thumb(list))) = self.pressed else {
            return None;
        };
        let track = self.converter_track(list)?;
        let state = self.converter.as_mut()?;
        let (_, limit) = state.list_extent(list)?;
        let (_, length) = thumb_span(track.height(), 0.0, limit)?;
        let top = position.y - track.top - state.thumb_grab;
        let moved = state.scroll_list_to(list, dragged_scroll(track.height(), limit, length, top));
        Some(SettingsOutcome::redraw(moved))
    }

    /// Where `list`'s track lay at the last frame.
    fn converter_track(&self, list: ScrollList) -> Option<LogicalRect> {
        let wanted = Target::Converter(ConverterTarget::Track(list));
        self.hits.iter().find(|(_, target)| *target == wanted).map(|(bounds, _)| *bounds)
    }
}

#[cfg(test)]
mod tests;
