//! The keyboard on a screen in dock form: one shortcut steps it through the
//! top bar, the shelf and the dock, and round again, passing over what is not
//! there. A bar never takes the front, so that a click on it leaves the app in
//! front as it was: a window that shows nothing and passes every click through
//! takes it in the bar's place, and its keys move a focus drawn on the bar
//! (`keys`). Losing the front ends the stop, as it closes any other surface,
//! and so does whatever takes the bar away or puts it aside: the front goes
//! back to the window that had it. The shelf's card holds the keyboard itself.

// Submodules.
mod holder;
mod keys;
mod rules;
#[cfg(test)]
mod wiring_tests;

// -- Crate Imports --
use super::AppState;
use super::start_close::StartClose;
use crate::config::BarPart;
use crate::platform::{ForeignWindow, WindowHandle, active_monitor, exclusive_fullscreen_front, mouse_button_held};
use crate::ui::KeyMove;
use holder::KeyHolder;
pub(super) use holder::give_front_exactly;
use rules::{Place, StepBar, next_place, step_screen};

/// The bar the keyboard is on.
#[derive(Clone, Copy)]
struct KeyStop {
    bar: WindowHandle,
    place: Place,
}

/// Which bar the keyboard is on, and the window that holds it, made at the
/// first step and kept.
#[derive(Default)]
pub(super) struct DockStep {
    holder: Option<KeyHolder>,
    stop: Option<KeyStop>,
    /// The focused element is being pressed: what the press closes does not
    /// end the stop.
    acting: bool,
    /// That press asked for another window to come forward.
    front_asked: bool,
}

/// The place a bar of `part` is, on a screen in dock form.
fn place_of(part: BarPart) -> Option<Place> {
    match part {
        BarPart::Whole => None,
        BarPart::TopBar => Some(Place::TopBar),
        BarPart::Dock => Some(Place::Dock),
    }
}

impl AppState {
    /// The shortcut: the keyboard goes to the next place of its screen, or to
    /// the first one, on the screen of the window in front.
    pub(super) fn on_dock_step(&mut self) {
        if self.dock_step.acting || self.bars_are_busy() {
            return;
        }
        let at = self.keyboard_now();
        let device = match at {
            Some((bar, _)) => self.bar_index(bar).map(|index| self.bars[index].monitor_device_name.clone()),
            None => self.device_to_step_on(),
        };
        let Some(device) = device else {
            return;
        };
        let bars = [Place::TopBar, Place::Dock].map(|place| self.bar_at(&device, place));
        let present = |place| match place {
            Place::TopBar => bars[0].is_some_and(|index| self.bars[index].bar.takes_key_focus()),
            Place::Shelf => bars[0].is_some_and(|index| self.shelf_shows_on(self.bars[index].handle)),
            Place::Dock => bars[1].is_some_and(|index| self.bars[index].bar.takes_key_focus()),
        };
        let Some(next) = next_place(at.map(|(_, place)| place), present) else {
            return;
        };
        self.close_ring();
        // Read before anything open gives way.
        let return_to = self.front_at_step();
        match (next, bars) {
            (Place::Shelf, _) => self.step_to_shelf(return_to),
            (Place::TopBar, [Some(index), _]) | (Place::Dock, [_, Some(index)]) => self.step_to_bar(index, next, return_to),
            _ => {}
        }
    }

    /// Whether the bars cannot take the keyboard now: they are being placed or
    /// moved, a screen tool holds them, a dialog of Hexway's is up, or a mouse
    /// button holds something on one.
    fn bars_are_busy(&self) -> bool {
        let held = mouse_button_held();
        self.render_device_lost
            || self.topology_settling
            || self.runs.dialog_open.get()
            || self.screen_tool.holds_bars()
            || self.shelf_dialog_up()
            || self.is_moving_bar()
            || self.tray_dragging()
            || self.bars.iter().any(|instance| instance.bar.is_dragging() || (held && instance.bar.is_pressed()))
    }

    /// The bar and the place the keyboard is on, the shelf's card included.
    fn keyboard_now(&self) -> Option<(WindowHandle, Place)> {
        let stop = self.dock_step.stop.map(|stop| (stop.bar, stop.place));
        stop.or_else(|| self.shelf_card_bar().map(|bar| (bar, Place::Shelf)))
    }

    /// The screen a first step goes to.
    fn device_to_step_on(&self) -> Option<String> {
        if exclusive_fullscreen_front() {
            return None;
        }
        let bars: Vec<StepBar<'_>> = self
            .bars
            .iter()
            .map(|bar| StepBar {
                device: &bar.monitor_device_name,
                docked: bar.spec.part != BarPart::Whole,
                main: bar.spec.is_main,
                covered: self.runs.chip.covered.contains(&bar.handle),
            })
            .collect();
        let front = active_monitor().map(|monitor| monitor.device_name);
        step_screen(front.as_deref(), &bars).map(str::to_owned)
    }

    /// The bar at `place` of the screen `device`, unless a fullscreen app put
    /// it aside.
    fn bar_at(&self, device: &str, place: Place) -> Option<usize> {
        self.bars.iter().position(|bar| {
            place_of(bar.spec.part) == Some(place)
                && bar.monitor_device_name.eq_ignore_ascii_case(device)
                && !self.runs.chip.covered.contains(&bar.handle)
        })
    }

    /// Put the keyboard on the bar at `index`: a dock out of sight comes up.
    fn step_to_bar(&mut self, index: usize, place: Place, return_to: Option<ForeignWindow>) {
        let bar = self.bars[index].handle;
        self.take_focus_off_bar();
        if !self.hold_keyboard_for(bar, return_to) {
            return;
        }
        self.dock_step.stop = Some(KeyStop { bar, place });
        // What was open closes with the front gone from it.
        self.close_start(StartClose::HandOver);
        self.close_flyout(false);
        self.close_status_flyout(false);
        self.close_shelf_card(false);
        self.show_popped(index);
        if !self.bars[index].bar.move_key_focus(KeyMove::First) {
            // It has not drawn yet.
            self.draw_bar_now(index);
            self.bars[index].bar.move_key_focus(KeyMove::First);
        }
        bar.invalidate_all();
        self.release_pop_holds();
        self.refresh_window_lists();
    }

    /// Open the shelf's card, which takes the keyboard from the bar.
    fn step_to_shelf(&mut self, return_to: Option<ForeignWindow>) {
        self.open_shelf_card_by_keyboard(return_to);
        self.close_start(StartClose::HandOver);
        self.close_flyout(false);
        self.close_status_flyout(false);
        // The front goes back only where the card could not take it.
        self.end_key_stop(true);
    }

    /// Whether the keyboard is on the bar `bar`, which stays out for it.
    pub(super) fn key_stop_on(&self, bar: WindowHandle) -> bool {
        self.dock_step.stop.is_some_and(|stop| stop.bar == bar)
    }

    /// Take the keyboard off the bar. With `give_back`, the front goes back to
    /// the window that had it, unless another took it since.
    pub(super) fn end_key_stop(&mut self, give_back: bool) {
        if self.dock_step.acting || self.dock_step.stop.is_none() {
            return;
        }
        self.take_focus_off_bar();
        self.dock_step.stop = None;
        self.let_keyboard_go(give_back);
        self.release_pop_holds();
        self.refresh_window_lists();
    }

    /// The bars changed, or fullscreen apps did: the keyboard leaves a bar
    /// that is gone, aside, or another part of its screen now.
    pub(super) fn end_lost_key_stop(&mut self) {
        let Some(stop) = self.dock_step.stop else {
            return;
        };
        let stands = self.bar_index(stop.bar).is_some_and(|index| place_of(self.bars[index].spec.part) == Some(stop.place));
        if !stands || self.runs.chip.covered.contains(&stop.bar) {
            self.end_key_stop(true);
        }
    }

    /// Something asks for another window to come forward: when an element
    /// pressed by its key does, the front is not taken back from that window.
    pub(super) fn note_front_asked(&mut self) {
        self.dock_step.front_asked |= self.dock_step.acting;
    }

    /// Take the ring off the bar it is drawn on.
    fn take_focus_off_bar(&mut self) {
        let index = self.dock_step.stop.and_then(|stop| self.bar_index(stop.bar));
        if let Some(instance) = index.map(|index| &mut self.bars[index])
            && instance.bar.clear_key_focus()
        {
            instance.handle.invalidate_all();
        }
    }
}
