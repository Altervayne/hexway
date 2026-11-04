//! The click trace's line for a click on a window button: its windows as
//! they show at the click and what the click does. Every window is read only
//! while the trace is on.

// -- Crate Imports --
use super::super::AppState;
use crate::app::windows::click_trace::{SlotClickLine, TracedWindow, target_file, traced_act};
use crate::app::windows::clicks::{ButtonState, ClickAct, ClickInput, PressActive};
use crate::app::windows::grouping::ListSlot;
use crate::platform::{trace_click, window_presence_bits};

impl AppState {
    /// Trace a click on a window button: its windows as they show now, and
    /// what the click does.
    pub(in crate::app::state) fn trace_slot_click(
        &self,
        slot: &ListSlot,
        (button, active): (&ButtonState<'_>, PressActive),
        (act, input): (ClickAct, ClickInput),
    ) {
        trace_click(|| {
            let pins = self.settings.session.store().pins();
            let model = &self.windows.model;
            let windows = slot.windows.iter().map(|bits| {
                let entry = model.entry(*bits);
                let path = entry.map_or("", |entry| entry.process.image_path.as_str());
                TracedWindow {
                    bits: *bits,
                    file: path.rsplit(['\\', '/']).next().unwrap_or(path),
                    presence: window_presence_bits(*bits),
                    asked_off: entry.is_some_and(|entry| entry.asked_off),
                    held: entry.is_some_and(|entry| entry.held),
                }
            });
            let minimized = |bits: isize| window_presence_bits(bits).is_some_and(|presence| presence.minimized);
            SlotClickLine {
                key: slot.key,
                pin: slot.pin.and_then(|index| pins.get(index)).map(|pin| (pin.id.as_str(), target_file(&pin.target))),
                windows: windows.collect(),
                launched: button.just_launched,
                guard: button.just_activated,
                picker: button.picker_open,
                front: active.foreground,
                act: traced_act(act, input, button, minimized),
            }
            .to_string()
        });
    }
}
