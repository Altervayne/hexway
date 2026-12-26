//! The window that is in front for a bar with the keyboard on it: made at the
//! first step, one pixel in the bar's middle, showing nothing. It keeps the
//! window that had the front, and gives the front back to it, also when the
//! session ends.

// -- Std Imports --
use std::cell::Cell;
use std::rc::Rc;

// -- Crate Imports --
use super::super::AppState;
use super::rules::FrontNow;
use crate::app::session_end::SessionEndWork;
use crate::platform::{
    Error, Foreground, ForeignWindow, ScreenRectangle, Window, WindowHandle, create_key_holder_window, foreground, foreign_window,
    return_focus, set_session_end_action, window_hidden,
};

/// The window, and what the front goes back to.
pub(super) struct KeyHolder {
    handle: WindowHandle,
    return_to: Rc<Cell<Option<ForeignWindow>>>,
    window: Window,
}

impl KeyHolder {
    fn new(spot: ScreenRectangle) -> Result<KeyHolder, Error> {
        let window = create_key_holder_window(spot)?;
        let (handle, return_to) = (window.handle(), Rc::new(Cell::new(None)));
        let kept = return_to.clone();
        set_session_end_action(SessionEndWork::ReturnKeyboard.rank(), move || {
            let return_to = kept.take();
            if handle.is_foreground() {
                give_front_exactly(return_to);
            }
        });
        Ok(KeyHolder { handle, return_to, window })
    }
}

/// Give the front to `return_to`, the desktop included, while it is there to
/// be seen. No other window is raised in its place.
pub(in crate::app::state) fn give_front_exactly(return_to: Option<ForeignWindow>) {
    if let Some(window) = return_to.filter(|window| !window_hidden(*window)) {
        return_focus(window);
    }
}

/// One pixel in the middle of `bar`: the window is then on the bar's screen.
fn spot_in(bar: ScreenRectangle) -> ScreenRectangle {
    let (left, top) = (bar.left + bar.width() / 2, bar.top + bar.height() / 2);
    ScreenRectangle { left, top, right: left + 1, bottom: top + 1 }
}

impl AppState {
    /// The window that has the front as a step begins, whatever it is, the
    /// desktop included; behind a surface of Hexway's, what that surface
    /// gives it back to.
    pub(super) fn front_at_step(&self) -> Option<ForeignWindow> {
        match foreground() {
            Foreground::Window(bits) => foreign_window(bits),
            Foreground::Hexway => self.front_at_press(),
            Foreground::Nothing => None,
        }
    }

    /// Bring the holder to the front for `bar`, the front to go back to
    /// `return_to`. Returns whether it has it; without it the keyboard is
    /// nowhere of Hexway's.
    pub(super) fn hold_keyboard_for(&mut self, bar: WindowHandle, return_to: Option<ForeignWindow>) -> bool {
        let spot = spot_in(bar.screen_bounds());
        if self.dock_step.holder.is_none() {
            match KeyHolder::new(spot) {
                Ok(holder) => self.dock_step.holder = Some(holder),
                Err(error) => eprintln!("hexway: the window that holds the keyboard for a bar could not be made: {error}"),
            }
        }
        let Some(holder) = self.dock_step.holder.as_ref() else {
            return false;
        };
        holder.return_to.set(return_to);
        holder.handle.move_to(spot);
        holder.window.show_activated();
        holder.handle.take_keyboard_focus();
        if holder.handle.is_foreground() {
            return true;
        }
        self.dock_step.stop = None;
        self.let_keyboard_go(true);
        self.release_pop_holds();
        eprintln!("hexway: the bar could not take the keyboard");
        false
    }

    /// Put the holder away, the front first going back where it came from
    /// with `give_back`, when no other window took it.
    pub(super) fn let_keyboard_go(&mut self, give_back: bool) {
        let Some(holder) = self.dock_step.holder.as_ref() else {
            return;
        };
        let return_to = holder.return_to.take();
        if give_back && (holder.handle.is_foreground() || foreground() == Foreground::Nothing) {
            give_front_exactly(return_to);
        }
        holder.window.hide();
    }

    /// Whether the keyboard is on a bar, and what the front goes back to then.
    pub(in crate::app::state) fn key_stop_front(&self) -> (bool, Option<ForeignWindow>) {
        let holds = self.dock_step.stop.is_some() && self.holds_keyboard();
        (holds, self.dock_step.holder.as_ref().and_then(|holder| holder.return_to.get()))
    }

    /// What has the front now, as a press of an element left it.
    pub(super) fn front_now(&self) -> FrontNow {
        match foreground() {
            Foreground::Hexway if self.holds_keyboard() => FrontNow::Holder,
            Foreground::Nothing => FrontNow::Nobody,
            Foreground::Hexway | Foreground::Window(_) => FrontNow::Other,
        }
    }

    pub(in crate::app::state) fn is_key_holder(&self, window: WindowHandle) -> bool {
        self.dock_step.holder.as_ref().is_some_and(|holder| holder.handle == window)
    }

    /// Whether the holder is in front still.
    fn holds_keyboard(&self) -> bool {
        self.dock_step.holder.as_ref().is_some_and(|holder| holder.handle.is_foreground())
    }

    /// The front moved: the keyboard leaves the bar once the holder lost it.
    pub(in crate::app::state) fn on_key_holder_activation(&mut self) {
        if !self.holds_keyboard() {
            self.end_key_stop(false);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::spot_in;
    use crate::platform::ScreenRectangle;

    #[test]
    fn the_holder_stands_inside_its_bar_on_any_screen() {
        for bar in [(0, 0, 1920, 32), (-2560, 200, 0, 288), (100, -40, 101, -39)] {
            let bar = ScreenRectangle { left: bar.0, top: bar.1, right: bar.2, bottom: bar.3 };
            let spot = spot_in(bar);
            assert_eq!((spot.width(), spot.height()), (1, 1));
            assert!(spot.left >= bar.left && spot.right <= bar.right && spot.top >= bar.top && spot.bottom <= bar.bottom, "{spot:?}");
        }
    }
}
