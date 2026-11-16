//! The ways into the history that are not a click on its bar element: the
//! link on a capture's chip, Start's History and the shortcut. Each leads to
//! the panel of a bar that shows the History element, opened as if its
//! element were clicked (the history counts as seen, the panel takes the
//! focus), or else to the history window. A module's own program has no bar,
//! so its ways lead to the window. Where a way leads is decided by `link_way`
//! and `keyboard_way`, pure.

// -- Crate Imports --
use super::super::AppState;
use crate::config::BarModule;
use crate::platform::ScreenRectangle;

/// What a bar says of itself to a way in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BarWay {
    /// The screen the bar is on.
    pub(super) screen: ScreenRectangle,
    /// The main bar.
    pub(super) main: bool,
    /// The bar is up and shows the History element.
    pub(super) shows: bool,
}

/// Where a way in leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// The panel of the bar at this place in the bars.
    Panel(usize),
    Window,
    /// No way in: a module's own program, until its window is verified.
    Nowhere,
}

/// Whether a module's own program offers ways into the history. The one
/// switch: off until the history window is known to open there.
pub(in crate::app::state) const fn lone_programs_reach_history() -> bool {
    false
}

/// Whether a chip carries the History link, in Hexway or in a module's own
/// program (`module`).
pub(in crate::app::state) const fn history_link_drawn(module: bool) -> bool {
    !module || lone_programs_reach_history()
}

/// What a way in leads to in a module's own program: the window once the
/// switch is on, else nowhere.
const fn lone_way() -> Way {
    if lone_programs_reach_history() { Way::Window } else { Way::Nowhere }
}

/// Where a chip's link leads: the panel of the bar on the chip's `screen`
/// when that bar shows History, else the window.
pub(super) fn link_way(bars: &[BarWay], screen: Option<ScreenRectangle>, module: bool) -> Way {
    if module {
        return lone_way();
    }
    let Some(screen) = screen else {
        return Way::Window;
    };
    bars.iter().position(|bar| bar.shows && bar.screen == screen).map_or(Way::Window, Way::Panel)
}

/// Where the shortcut leads: the main bar's panel when it shows History,
/// else the first bar that does, else the window.
pub(super) fn keyboard_way(bars: &[BarWay], module: bool) -> Way {
    if module {
        return lone_way();
    }
    let main = bars.iter().position(|bar| bar.shows && bar.main);
    main.or_else(|| bars.iter().position(|bar| bar.shows)).map_or(Way::Window, Way::Panel)
}

impl AppState {
    /// What each bar says to a way in, in the bars' order.
    fn history_bars(&self) -> Vec<BarWay> {
        let shows = |bar: &super::super::bar_instance::BarInstance| bar.shown && bar.spec.lineup.contains(BarModule::History);
        self.bars.iter().map(|bar| BarWay { screen: bar.monitor_bounds, main: bar.spec.is_main, shows: shows(bar) }).collect()
    }

    /// The link on a capture's chip made on `screen`.
    pub(in crate::app::state) fn open_history_link(&mut self, screen: Option<ScreenRectangle>) {
        let way = link_way(&self.history_bars(), screen, self.role.is_module());
        self.go_history_way(way, false);
    }

    /// The history's shortcut: its panel on a bar that shows History, with
    /// the first row focused, or its window.
    pub(in crate::app::state) fn open_history_panel_by_keyboard(&mut self) {
        let way = keyboard_way(&self.history_bars(), self.role.is_module());
        self.go_history_way(way, true);
    }

    /// Start's History: the window, counted as seen.
    pub(in crate::app::state) fn open_history_from_start(&mut self) {
        self.open_modules_history();
    }

    /// Go where `way` leads; a panel that cannot open from its bar leads to
    /// the window.
    fn go_history_way(&mut self, way: Way, keyboard: bool) {
        match way {
            Way::Panel(index) if self.open_history_panel_on(index, keyboard) => {}
            Way::Nowhere => {}
            _ => self.open_modules_history(),
        }
    }

    /// Open the History panel from the element of the bar at `index`.
    /// Returns whether it could: the bar must have laid the element out.
    fn open_history_panel_on(&mut self, index: usize, keyboard: bool) -> bool {
        let Some(bar) = self.bars.get(index) else {
            return false;
        };
        let (handle, Some(anchor)) = (bar.handle, bar.bar.history_anchor()) else {
            return false;
        };
        let return_to = self.return_window(self.press_active_now().previous);
        self.open_history_panel(handle, anchor, return_to, (false, keyboard));
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarWay, Way, keyboard_way, link_way};
    use crate::platform::ScreenRectangle;

    const LEFT: ScreenRectangle = ScreenRectangle { left: 0, top: 0, right: 1920, bottom: 1080 };
    const RIGHT: ScreenRectangle = ScreenRectangle { left: 1920, top: 0, right: 3840, bottom: 1080 };

    fn bar(screen: ScreenRectangle, main: bool, shows: bool) -> BarWay {
        BarWay { screen, main, shows }
    }

    #[test]
    fn a_chip_s_link_opens_the_panel_of_the_bar_on_its_screen_when_that_bar_shows_history_else_the_window() {
        let bars = [bar(LEFT, true, true), bar(RIGHT, false, false)];
        assert_eq!(link_way(&bars, Some(LEFT), false), Way::Panel(0));
        assert_eq!(link_way(&bars, Some(RIGHT), false), Way::Window, "that bar has the element off");
        let both = [bar(LEFT, true, false), bar(RIGHT, false, true)];
        assert_eq!(link_way(&both, Some(RIGHT), false), Way::Panel(1), "the bar of the chip's screen, not the main one");
        assert_eq!(link_way(&both, Some(LEFT), false), Way::Window, "the main bar shows none, and no other bar stands in");
        assert_eq!(link_way(&bars, None, false), Way::Window, "a chip with no screen");
        assert_eq!(link_way(&[], Some(LEFT), false), Way::Window, "no bar at all");
    }

    #[test]
    fn a_module_s_own_program_has_no_way_in_and_draws_no_link_while_its_window_is_unverified() {
        let bars = [bar(LEFT, true, true)];
        assert!(!super::lone_programs_reach_history());
        assert_eq!(link_way(&bars, Some(LEFT), true), Way::Nowhere);
        assert_eq!(keyboard_way(&bars, true), Way::Nowhere);
        assert!(!super::history_link_drawn(true), "no link on a lone program's chips");
        assert!(super::history_link_drawn(false), "Hexway's chips keep it");
    }

    #[test]
    fn the_shortcut_picks_the_main_bar_that_shows_history_then_any_that_does_then_the_window() {
        let main_shows = [bar(RIGHT, false, true), bar(LEFT, true, true)];
        assert_eq!(keyboard_way(&main_shows, false), Way::Panel(1), "the main bar first");
        let other_shows = [bar(LEFT, true, false), bar(RIGHT, false, true)];
        assert_eq!(keyboard_way(&other_shows, false), Way::Panel(1), "the main bar shows none");
        let none = [bar(LEFT, true, false), bar(RIGHT, false, false)];
        assert_eq!(keyboard_way(&none, false), Way::Window);
        assert_eq!(keyboard_way(&[], false), Way::Window);
    }
}
