//! The hidden icons' face held open for an app's menu (`crate::tray`'s
//! `FaceMenu` and `FaceMenuHold` decide): a right-click or the menu key on an
//! icon in the face starts a watch on that app's menus before the gesture
//! goes, the face's loss of activation to the app leaves it open while the
//! menu is awaited or shows, and the face closes once the menu ends, the wait
//! runs out with no menu, or the hold reaches its ceiling. A face that still
//! holds the focus then (the app showed nothing) stays, top-most again; one
//! without it closes. While held, the face is placed without any change of
//! order, and stands just under an app's own menu that is not top-most. The
//! hold goes with the face.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::surface_timers::TRAY_MENU_TIMER;
use super::cell_id;
use crate::platform::{MenuWatch, take_menu_signals, trace_menu_hold};
use crate::tray::{FaceMenu, FaceOrder, MenuHold};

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
        let owner = icon.process.id;
        let Some(watch) = MenuWatch::start(owner) else {
            trace_menu_hold(|| format!("no watch for the icon's process {owner}: nothing held"));
            return;
        };
        let menu = FaceMenu::new(Instant::now(), owner);
        let next = menu.next_look();
        self.tray.face_menu.start(menu, watch);
        self.look_at_face_menu_by(next);
    }

    /// Whether the face is held open for an app's menu now.
    pub(in crate::app::state) fn face_held_for_menu(&self) -> bool {
        self.tray.face_menu.holds(self.tray_panel_open(), Instant::now())
    }

    /// The watched menus opened or closed: the face closes once the menu
    /// ends.
    pub(super) fn follow_face_menu(&mut self) {
        let followed = self.tray.face_menu.follow(take_menu_signals(), Instant::now());
        if let Some((watch, processes)) = self.tray.face_menu.watched() {
            watch.follow_processes(processes);
            trace_menu_hold(|| format!("{followed:?} following processes {processes:?}"));
        }
        self.act_on_face_menu(followed);
    }

    /// The wait for the menu, or the hold's ceiling, ran out.
    pub(in crate::app::state) fn on_face_menu_timer(&mut self) {
        self.host.handle().stop_timer(TRAY_MENU_TIMER);
        let looked = self.tray.face_menu.follow([], Instant::now());
        trace_menu_hold(|| format!("{looked:?} when the timer ran out"));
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
            Some((MenuHold::Holds, next)) => {
                // An app's own menu that is not top-most shows over the face.
                if let FaceOrder::Below(above) = self.tray.face_menu.order(Instant::now()) {
                    self.status_flyout.handle.place_below(above);
                }
                self.look_at_face_menu_by(next);
            }
            Some((MenuHold::Ends, _)) => self.end_face_menu(),
        }
    }

    /// The hold is over: the watch goes, and the face with it unless it
    /// holds the focus; a face that stays is top-most again.
    fn end_face_menu(&mut self) {
        self.forget_face_menu();
        if !self.tray_panel_open() {
            return;
        }
        let focused = self.status_flyout.handle.is_foreground();
        trace_menu_hold(|| format!("over: the face {}", if focused { "stays, top-most" } else { "closes" }));
        if focused {
            let face = self.status_flyout.handle;
            face.move_to(face.screen_bounds());
            self.place_and_draw_status();
        } else {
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
