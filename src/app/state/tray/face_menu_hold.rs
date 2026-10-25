//! The hidden icons' face held open for an app's menu (`crate::tray`'s
//! `FaceMenu` and `FaceMenuHold` decide): a right-click or the menu key on an
//! icon in the face starts a watch on that app's menus before the gesture
//! goes, the face's loss of activation to the app leaves it open while the
//! menu is awaited or shows, and the face closes once the menu ends, the wait
//! runs out with no menu, or the hold reaches its ceiling. A face that still
//! holds the focus then (the app showed nothing) stays; one without it
//! closes. The hold goes with the face.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::surface_timers::TRAY_MENU_TIMER;
use super::cell_id;
use crate::platform::{MenuWatch, take_menu_signals};
use crate::tray::{FaceMenu, MenuHold};

impl AppState {
    /// The face asks the icon `id`'s app for its menu: hold the face open
    /// for it. Without a watch on the app's menus nothing is held, and the
    /// face closes as it loses activation.
    pub(in crate::app::state) fn hold_face_for_menu(&mut self, id: u64) {
        self.tray.face_menu.forget();
        if !self.tray_panel_open() {
            return;
        }
        let Some(icon) = self.tray.live.icons.iter().find(|icon| cell_id(icon.key) == id) else {
            return;
        };
        let Some(watch) = MenuWatch::start(icon.process.id) else {
            return;
        };
        let menu = FaceMenu::new(Instant::now());
        self.tray.face_menu.start(menu, watch);
        self.look_at_face_menu_by(menu.next_look());
    }

    /// Whether the face is held open for an app's menu now.
    pub(in crate::app::state) fn face_held_for_menu(&self) -> bool {
        self.tray.face_menu.holds(self.tray_panel_open(), Instant::now())
    }

    /// The watched menus opened or closed: the face closes once the menu
    /// ends.
    pub(super) fn follow_face_menu(&mut self) {
        let followed = self.tray.face_menu.follow(take_menu_signals(), Instant::now());
        self.act_on_face_menu(followed);
    }

    /// The wait for the menu, or the hold's ceiling, ran out.
    pub(in crate::app::state) fn on_face_menu_timer(&mut self) {
        self.host.handle().stop_timer(TRAY_MENU_TIMER);
        let looked = self.tray.face_menu.follow([], Instant::now());
        self.act_on_face_menu(looked);
    }

    /// The face closed: its hold and its timer go with it.
    pub(in crate::app::state) fn forget_face_menu(&mut self) {
        self.host.handle().stop_timer(TRAY_MENU_TIMER);
        self.tray.face_menu.forget();
    }

    fn act_on_face_menu(&mut self, verdict: Option<(MenuHold, Instant)>) {
        match verdict {
            None => {}
            Some((MenuHold::Holds, next)) => self.look_at_face_menu_by(next),
            Some((MenuHold::Ends, _)) => self.end_face_menu(),
        }
    }

    /// The hold is over: the watch goes, and the face with it unless it
    /// holds the focus.
    fn end_face_menu(&mut self) {
        self.forget_face_menu();
        if self.tray_panel_open() && !self.status_flyout.handle.is_foreground() {
            self.close_status_flyout(false);
        }
    }

    fn look_at_face_menu_by(&mut self, at: Instant) {
        let wait = at.saturating_duration_since(Instant::now());
        if self.host.handle().start_interval_timer(TRAY_MENU_TIMER, wait).is_err() {
            self.end_face_menu();
        }
    }
}
