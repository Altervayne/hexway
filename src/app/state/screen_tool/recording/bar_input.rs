//! The control bar's pointer: a click on one of its buttons becomes the
//! flow's event, and a press on its handle (the dot and the time) drags the
//! bar within the screens' work areas, never over the recorded area unless
//! captures leave the bar out; it then stays where it was put and draws at
//! that screen's scale. The bar never takes the focus, so no key ever
//! reaches it.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::run_chip::chip_pointer_event;
use super::super::overlay::virtual_rect;
use super::chrome::{BarDrag, screen_rectangle};
use crate::platform::{MouseButton, MouseEvent, cursor_position, enumerate_monitors};
use crate::screen_tools::{FlowEvent, VirtualRect};
use crate::ui::RecordBarAction;

/// The flow's event for a click on `action` at `now`.
pub(super) fn bar_event(action: RecordBarAction, now: Instant) -> FlowEvent {
    match action {
        RecordBarAction::Cancel => FlowEvent::Cancel,
        RecordBarAction::Stop => FlowEvent::Stop,
        RecordBarAction::PauseOrResume => FlowEvent::PauseOrResume(now),
        RecordBarAction::Mute(track) => FlowEvent::Mute(track),
        RecordBarAction::Discard => FlowEvent::DiscardAsked(now),
        RecordBarAction::DiscardYes => FlowEvent::DiscardConfirmed { at: now, repeat: false },
        RecordBarAction::KeepRecording => FlowEvent::KeepRecording,
    }
}

impl AppState {
    /// A pointer event on the recording's bar.
    pub(in crate::app::state::screen_tool) fn on_record_bar_mouse(&mut self, event: MouseEvent) {
        let Some(chrome) = self.screen_tool.recording.as_mut().and_then(|recording| recording.chrome.as_mut()) else {
            return;
        };
        let pointer = cursor_position();
        match (event, chrome.drag.as_ref(), pointer) {
            (MouseEvent::Pressed { button: MouseButton::Left, position, .. }, _, Some(from)) => {
                if chrome.painter.grabs(chrome.bar.surface.to_bar_local(position)) {
                    let works = enumerate_monitors().unwrap_or_default().iter().map(|monitor| virtual_rect(monitor.work_area)).collect();
                    let corner = (chrome.bar.placement.left, chrome.bar.placement.top);
                    chrome.drag = Some(BarDrag { from, corner, works });
                    return;
                }
            }
            (MouseEvent::Moved { .. }, Some(drag), Some(at)) => {
                let (left, top) = (drag.corner.0 + at.x - drag.from.x, drag.corner.1 + at.y - drag.from.y);
                let placement = chrome.bar.placement;
                let wanted = VirtualRect { left, top, right: left + placement.width(), bottom: top + placement.height() };
                if let Some(moved) = chrome.dragged_to(wanted, &drag.works) {
                    chrome.dragged = Some((moved.left, moved.top));
                    if let Err(error) = chrome.place_bar(screen_rectangle(moved)) {
                        self.note_render_failure("the recording's bar did not move", &error);
                    }
                }
                return;
            }
            (MouseEvent::Released { button: MouseButton::Left, .. } | MouseEvent::CaptureLost, Some(_), _) => {
                // Drawn at once where it landed, at that screen's scale.
                chrome.drag = None;
                return self.record_drawn();
            }
            _ => {}
        }
        let Some(event) = chip_pointer_event(&chrome.bar.surface, event) else {
            return;
        };
        let (redraw, chosen) = chrome.painter.on_pointer(event);
        match chosen {
            Some(action) => self.on_record_flow(bar_event(action, Instant::now())),
            None if redraw => self.record_drawn(),
            None => {}
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::bar_event;
    use crate::screen_tools::{FlowEvent, Track};
    use crate::ui::RecordBarAction;
    use std::time::Instant;

    #[test]
    fn a_click_on_the_bar_is_the_flow_s_event_and_the_confirm_s_yes_is_never_a_repeat() {
        let now = Instant::now();
        assert_eq!(bar_event(RecordBarAction::Cancel, now), FlowEvent::Cancel);
        assert_eq!(bar_event(RecordBarAction::Stop, now), FlowEvent::Stop);
        assert_eq!(bar_event(RecordBarAction::PauseOrResume, now), FlowEvent::PauseOrResume(now));
        assert_eq!(bar_event(RecordBarAction::Mute(Track::SystemSound), now), FlowEvent::Mute(Track::SystemSound));
        assert_eq!(bar_event(RecordBarAction::Discard, now), FlowEvent::DiscardAsked(now));
        assert_eq!(bar_event(RecordBarAction::DiscardYes, now), FlowEvent::DiscardConfirmed { at: now, repeat: false });
        assert_eq!(bar_event(RecordBarAction::KeepRecording, now), FlowEvent::KeepRecording);
    }
}
