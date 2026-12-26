//! The menu of the window a top bar names: a press on the name opens it
//! under the cell, taking the keyboard with no row marked, and a second press
//! closes it. It stays on the window it opened for, whatever comes in front,
//! its rows following that window's state; it closes once the window is gone,
//! out of sight, or its bar draws in another style. Closing gives the front
//! back to the window that had it before the press.

// -- Crate Imports --
use super::menu_facts::{ScreenAt, Standing, facts_of, other_screens};
use super::super::AppState;
use super::{Named, NamedWindow};
use crate::app::windows::menu_capture::MenuCapture;
use crate::config::BarStyle;
use crate::platform::{
    Foreground, ForeignWindow, WindowHandle, accepts_messages, foreground, foreign_window, has_owner_window, window_menu_state,
};
use crate::ui::{AppMenuFacts, FlyoutKind, FlyoutRow, OtherScreen, WidgetAction, WindowButtonHit, WindowFlyout, app_menu_rows, screen_number};

/// What the menu opens for: no button, so every window button still answers
/// as itself while it is open.
const APP_MENU_KEY: u64 = 0x4150_504E_414D_454D;
const APP_MENU_HIT: WindowButtonHit = WindowButtonHit::Slot(APP_MENU_KEY);

/// The menu as it is open.
pub(super) struct OpenMenu {
    pub(super) subject: Named,
    /// The devices its move rows go to, in their order.
    pub(super) screens: Vec<String>,
    style: BarStyle,
}

/// A press that opens the menu, and the window that had the front before it.
#[derive(Clone, Copy)]
pub(in crate::app::state) struct AppMenuPress {
    return_to: Option<ForeignWindow>,
}

/// What gets the front back when the menu closes. One of Hexway's `surfaces`
/// in front closes with the press, so it is what that surface would have given
/// it to; else the window in `front`, a dialog as itself.
fn front_before(surfaces: [(bool, Option<ForeignWindow>); 4], front: impl FnOnce() -> Option<ForeignWindow>) -> Option<ForeignWindow> {
    match surfaces.into_iter().find(|(in_front, _)| *in_front) {
        Some((_, return_to)) => return_to,
        None => front(),
    }
}

impl AppState {
    /// Whether the name's menu is open on `bar`.
    pub(super) fn app_menu_open(&self, bar: WindowHandle) -> bool {
        self.flyout_open_for(bar, APP_MENU_HIT)
    }

    /// Read a press on `bar` that `opens` something, before it closes what is
    /// open: one on the name opens its menu, unless the menu is open there.
    pub(in crate::app::state) fn app_menu_press(&self, bar: WindowHandle, opens: Option<WidgetAction>) -> Option<AppMenuPress> {
        if opens != Some(WidgetAction::OpenAppMenu) || self.app_menu_open(bar) {
            return None;
        }
        Some(AppMenuPress { return_to: self.front_at_press() })
    }

    /// The window in front before a press that opens a surface of Hexway's,
    /// which gives the front back to it when it closes.
    pub(in crate::app::state) fn front_at_press(&self) -> Option<ForeignWindow> {
        let surfaces = [
            (self.start.visible, self.start.return_to),
            (self.flyout.visible && self.flyout.handle.is_foreground(), self.flyout.return_to),
            (self.status_flyout.visible && self.status_flyout.handle.is_foreground(), self.status_flyout.return_to),
            self.shelf_card_front(),
        ];
        let front = match foreground() {
            Foreground::Window(bits) => Some(bits),
            Foreground::Hexway | Foreground::Nothing => None,
        };
        let dialog = || front.filter(|bits| has_owner_window(*bits)).and_then(foreign_window);
        let own = || self.own_in_front().and_then(|own| own.handle.as_foreign());
        front_before(surfaces, || own().or_else(|| self.return_window(front)).or_else(dialog))
    }

    /// Open the menu of the window `bar` names, under its name.
    pub(in crate::app::state) fn open_app_menu(&mut self, bar: WindowHandle, press: AppMenuPress) {
        let Some(index) = self.bars.iter().position(|instance| instance.handle == bar) else {
            return;
        };
        // A name just changed has no place before the bar draws it.
        if self.bars[index].bar.app_name_anchor().is_none() {
            self.draw_bar_now(index);
        }
        let named = self.app_menus.named.iter().find(|(named_on, _)| *named_on == bar).map(|(_, named)| *named);
        let anchor = self.bars[index].bar.app_name_anchor();
        let (Some(subject), Some(anchor)) = (named, anchor) else {
            return;
        };
        let Some((facts, screens)) = self.app_menu_facts(subject) else {
            return;
        };
        let style = self.settings.effective.look.start_style;
        let rows = app_menu_rows(&facts, self.catalog());
        let flyout = WindowFlyout::new(FlyoutKind::AppMenu, rows, style, None, self.catalog()).without_mark();
        self.app_menus.open = Some(OpenMenu { subject, screens, style });
        self.flyout.captured = MenuCapture::default();
        self.flyout.anchor = Some(anchor);
        self.open_flyout(bar, APP_MENU_HIT, flyout, press.return_to);
    }

    /// What the menu of `subject` shows now, and the devices its move rows go
    /// to; `None` once the window is gone, minimized, or on another desktop.
    fn app_menu_facts(&self, subject: Named) -> Option<(AppMenuFacts, Vec<String>)> {
        match subject {
            Named::App(subject) => self.foreign_menu_facts(subject),
            Named::Own(subject) => self.own_menu_facts(subject),
        }
    }

    fn foreign_menu_facts(&self, subject: NamedWindow) -> Option<(AppMenuFacts, Vec<String>)> {
        let window = subject.window;
        let entry = self.windows.model.entry_of(window).filter(|entry| entry.generation == subject.generation && entry.is_listed())?;
        let state = window_menu_state(window).filter(|state| !state.minimized)?;
        let standing = Standing { refused: self.windows.refused.contains(&window), accepts: accepts_messages(window) };
        let (others, devices) = self.screens_beside(entry.reading.screen.as_deref());
        Some((facts_of(state, standing, others), devices))
    }

    /// Every screen but the one named `own`, as the move rows show them, and
    /// their devices in the same order.
    pub(super) fn screens_beside(&self, own: Option<&str>) -> (Vec<OtherScreen>, Vec<String>) {
        let screens: Vec<ScreenAt> = self
            .settings
            .screens
            .iter()
            .enumerate()
            .map(|(index, screen)| ScreenAt {
                number: screen_number(&screen.monitor.device_name, index + 1),
                left: screen.monitor.bounds.left,
                device: screen.monitor.device_name.clone(),
            })
            .collect();
        other_screens(&screens, own)
    }

    /// The windows changed while the menu is open: its rows follow, or it
    /// closes.
    pub(in crate::app::state) fn refresh_app_menu(&mut self) {
        let style = self.settings.effective.look.start_style;
        let open = self.app_menus.open.as_ref().filter(|open| open.style == style).map(|open| open.subject);
        let Some((facts, screens)) = open.and_then(|subject| self.app_menu_facts(subject)) else {
            self.close_flyout(true);
            return;
        };
        let rows: Vec<FlyoutRow> = app_menu_rows(&facts, self.catalog());
        if let Some(open) = &mut self.app_menus.open {
            open.screens = screens;
        }
        match &mut self.flyout.flyout {
            Some(flyout) if flyout.rows() != rows.as_slice() => flyout.renew_rows(rows),
            _ => return,
        }
        self.place_and_draw_flyout();
    }

    /// After a frame of bar `index`: the menu follows the name where it was
    /// drawn, and stays where it is while the bar has no name to show.
    pub(in crate::app::state) fn follow_app_name(&mut self, index: usize) {
        let Some(bar) = self.bars.get(index).filter(|bar| self.app_menu_open(bar.handle)) else {
            return;
        };
        let anchor = bar.bar.app_name_anchor();
        if anchor.is_some() && anchor != self.flyout.anchor {
            self.flyout.anchor = anchor;
            self.place_and_draw_flyout();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::front_before;
    use crate::platform::ForeignWindow;

    #[test]
    fn the_front_goes_back_past_a_surface_that_closes_with_the_press() {
        let [app, start, flyout, status, shelf] = [1, 2, 3, 4, 5].map(|bits| Some(ForeignWindow::for_test(bits, 9)));
        let surfaces = [start, flyout, status, shelf];
        let before = |shown: Option<usize>| front_before(std::array::from_fn(|index| (shown == Some(index), surfaces[index])), || app);
        assert_eq!(before(None), app);
        for (index, surface) in surfaces.into_iter().enumerate() {
            assert_eq!(before(Some(index)), surface);
        }
        let start_alone = [(true, None), (false, flyout), (false, status), (false, shelf)];
        assert_eq!(front_before(start_alone, || app), None, "it had none to give back to");
    }
}
