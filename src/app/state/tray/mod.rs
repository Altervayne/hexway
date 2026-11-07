//! The tray on the UI side. The role is held only while Hexway replaces the
//! Windows taskbar, through one entry, `take_tray_role` and
//! `give_back_tray_role`, which the takeover calls; until it does, nothing
//! takes the role and the tray draws nothing. Each hand-over from the tray
//! thread is a whole value: the UI arranges it against the person's records
//! and Windows' own choices, feeds the main bar, asks for each picture at the
//! bar's exact size, and tells the tray thread where the icons now draw.
//! The tray panel's shortcut is registered only while the role is held.

// Submodules.
mod badge_pictures;
mod banner_pictures;
mod badge_view;
mod call_view;
mod face_menu_hold;
mod ghost_place;
mod picture_upkeep;
mod start_badges;
mod thumb_view;
mod tray_badges;
mod tray_balloons;
mod tray_blink;
mod tray_drag;
mod tray_input;
mod tray_launch_grant;
mod tray_menu;
mod tray_panel;
mod tray_pictures;
mod tray_view;
mod tray_windows_icons;

pub(super) use call_view::{name_calls_at_calm_end, refresh_lists};
pub(super) use tray_balloons::BannerWindow;
pub(super) use tray_view::cell_id;

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use crate::platform::{TrayHost, TrayOrder, TraySnapshot, WorkerPoster};

/// How long after Hexway opened an app's menu from the keyboard the app may
/// hand the focus back to the tray and have the panel open again.
const KEYBOARD_MENU_FOCUS: std::time::Duration = std::time::Duration::from_secs(10);

/// The tray role, held or not.
#[derive(Default)]
pub(super) struct TrayRole {
    host: Option<TrayHost>,
}

impl TrayRole {
    /// Take the role, waking `poster`'s window at each hand-over. Says why
    /// on the error stream when it cannot.
    pub(super) fn take(&mut self, poster: WorkerPoster) {
        if self.host.is_some() {
            return;
        }
        match TrayHost::take(poster) {
            Ok(host) => self.host = Some(host),
            Err(error) => eprintln!("hexway: the tray role was not taken: {error}"),
        }
    }

    /// Give the role back, waiting a bounded time for the tray to let go.
    pub(super) fn give_back(&mut self) {
        if let Some(host) = self.host.take() {
            host.give_back();
        }
    }

    pub(super) fn host(&self) -> Option<&TrayHost> {
        self.host.as_ref()
    }

    pub(super) fn holds(&self) -> bool {
        self.host.is_some()
    }
}

/// A press on a tray element, until its release.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct TrayPress {
    pub(super) bar: crate::platform::WindowHandle,
    pub(super) hit: crate::ui::TrayHit,
    pub(super) button: crate::platform::MouseButton,
    pub(super) at: crate::render::LogicalPoint,
}

/// What the UI thread keeps of the tray.
#[derive(Default)]
pub(super) struct TraySide {
    /// Hexway replaces the Windows taskbar: the role is held only then. The
    /// takeover sets it.
    pub(super) replaces_taskbar: bool,
    pub(super) role: TrayRole,
    /// The newest hand-over from the tray thread.
    pub(super) live: TraySnapshot,
    pub(super) press: Option<TrayPress>,
    /// The last left click on the bar or in the hidden icons' face, for
    /// telling a double click: the icon, where, and when.
    pub(super) last_click: Option<crate::tray::LastClick>,
    /// The icon under the pointer, and when its app last heard it; whether
    /// the pointer is over the tray at all.
    pub(super) hovered: Option<(u64, Instant)>,
    pub(super) hover_in_tray: bool,
    /// Icons whose app refused a click: it runs as administrator.
    pub(super) refused: Vec<u64>,
    /// The icon Hexway's own menu is open for.
    pub(super) menu_for: Option<u64>,
    /// The newest balloon seen, when the hidden icons last opened.
    pub(super) seen_balloon: u64,
    /// Pictures asked of the imagery worker, and those that never read.
    pub(super) asked: Vec<u64>,
    pub(super) unreadable: Vec<u64>,
    /// Each live icon's id and the serial of its newest picture that reached
    /// the device: drawn while a newer one is on its way.
    pub(super) landed: Vec<(u64, u64)>,
    /// Every picture asked for and kept, as its icon, serial and key, and
    /// those retired, as serial and key, until nothing draws them.
    pub(super) pictures: Vec<(u64, u64, u64)>,
    pub(super) retired: Vec<(u64, u64)>,
    /// Energy saver as the tray thread last heard it.
    pub(super) calm: Option<bool>,
    /// The icon whose own popup was opened, to be told it closes.
    pub(super) popup: Option<u64>,
    /// The icons the Tray page last listed.
    pub(super) listed: Vec<crate::ui::TrayLine>,
    /// The icon whose app's menu Hexway last opened from the keyboard, and
    /// when.
    pub(super) keyboard_menu: Option<(u64, Instant)>,
    /// Icons their apps hid in the last second, and when: their slots stay.
    pub(super) blinking: Vec<(u64, Instant)>,
    /// Hexway's own banners for balloons Windows could not be told of.
    pub(super) balloons: tray_balloons::BalloonSide,
    /// A press on an icon, and the drag it may become.
    pub(super) drag: Option<tray_drag::TrayDrag>,
    /// The apps' overlay icons and progress, as the tray thread last handed
    /// them over.
    pub(super) badges: tray_badges::BadgeSide,
    /// The app's menu the hidden icons' face is held open for, and the watch
    /// on its process's menus.
    pub(super) face_menu: crate::tray::FaceMenuHold<crate::platform::MenuWatch>,
}

impl AppState {
    /// Hold the tray role while Hexway replaces the Windows taskbar, and only
    /// then.
    pub(super) fn follow_tray_role(&mut self) {
        match (self.tray.replaces_taskbar, self.tray.role.holds()) {
            (true, false) => self.take_tray_role(),
            (false, true) => self.give_back_tray_role(),
            _ => {}
        }
    }

    /// Take the tray role: Hexway's tray window becomes the one apps find.
    pub(super) fn take_tray_role(&mut self) {
        let poster = self.host.handle().worker_poster();
        self.tray.role.take(poster);
        // A new tray thread starts at full pace: it hears energy saver anew.
        self.tray.calm = None;
        self.follow_tray_calm();
        self.sync_hive_hotkeys();
        self.refresh_settings_window();
    }

    /// Give the tray role back: the tray thread lets go and the bar's tray
    /// empties.
    pub(super) fn give_back_tray_role(&mut self) {
        self.tray.role.give_back();
        self.tray.live = TraySnapshot::default();
        // No icon lives: none falls back on a picture, and every picture goes
        // once nothing draws it.
        self.forget_gone_tray_pictures(&[]);
        self.clear_badges();
        self.close_all_banners();
        self.close_tray_panel();
        self.refresh_tray();
        self.sync_hive_hotkeys();
        self.refresh_settings_window();
    }

    /// The tray thread handed over a new model or a new badge book, or the
    /// menu the face waits on moved: each is taken on its own.
    pub(super) fn on_tray_changed(&mut self) {
        self.follow_face_menu();
        self.take_badges();
        let Some(snapshot) = self.tray.role.host().and_then(TrayHost::take_snapshot) else {
            return;
        };
        if !snapshot.held {
            eprintln!("hexway: the tray let go of its role on its own; Windows' own tray shows the icons again");
            self.give_back_tray_role();
            self.tray_role_lost();
            return;
        }
        let asked_focus = self.focus_handed_back(&snapshot);
        self.follow_tray_blinks(&snapshot);
        self.tray.live = snapshot;
        let live: Vec<u64> = self.tray.live.icons.iter().map(|icon| cell_id(icon.key)).collect();
        self.tray.refused.retain(|id| live.contains(id));
        self.forget_gone_tray_pictures(&live);
        self.follow_balloons();
        self.refresh_tray();
        self.refresh_hover_card();
        if let Some(id) = asked_focus {
            self.open_tray_panel_by_keyboard();
            self.focus_tray_panel_on(id);
        }
    }

    /// The icon whose app handed the focus back to the tray in `snapshot`,
    /// when Hexway opened that app's menu from the keyboard in the last 10
    /// s: the panel opens on it again. An app can never use it to make Hexway
    /// take the keyboard on its own.
    fn focus_handed_back(&mut self, snapshot: &TraySnapshot) -> Option<u64> {
        let (id, at) = self.tray.keyboard_menu?;
        if at.elapsed() > KEYBOARD_MENU_FOCUS {
            self.tray.keyboard_menu = None;
            return None;
        }
        let before = self.tray.live.icons.iter().find(|icon| cell_id(icon.key) == id).map(|icon| icon.focus_asked);
        let now = snapshot.icons.iter().find(|icon| cell_id(icon.key) == id).map(|icon| icon.focus_asked);
        match (before, now) {
            (Some(before), Some(now)) if now > before => {
                self.tray.keyboard_menu = None;
                Some(id)
            }
            _ => None,
        }
    }

    /// Energy saver began or ended: animated icons step once a second.
    pub(super) fn follow_tray_calm(&mut self) {
        let calm = self.status.power.energy_saver();
        if self.tray.calm == Some(calm) {
            return;
        }
        if let Some(host) = self.tray.role.host() {
            host.order(TrayOrder::SetCalm(calm));
            self.tray.calm = Some(calm);
        }
    }

    /// Open the Tray page; the tray thread reads Windows' own list again for
    /// it.
    pub(super) fn open_tray_settings(&mut self) {
        if let Some(host) = self.tray.role.host() {
            host.order(TrayOrder::ReadPromoted);
        }
        self.open_settings_on(crate::ui::Page::Tray);
    }

    /// Ask the tray thread to remove every icon whose app is gone.
    pub(super) fn prune_tray(&mut self) {
        if let Some(host) = self.tray.role.host() {
            host.order(TrayOrder::Prune);
        }
    }
}
