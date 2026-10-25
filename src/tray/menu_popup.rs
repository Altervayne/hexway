//! The windows an app shows for its menu when the menu is not Windows' own
//! (Electron, CEF, Qt and other toolkits draw a popup of their own, often
//! from a helper process, and may reuse it without showing it again),
//! followed while the hidden icons' face waits on that menu, and where the
//! face then stands among the windows.
//!
//! While the menu is awaited, the foreground moving to any window but
//! Hexway's adopts that window's process as the menu's, and counts as the
//! menu showing; a visible captioned window that could stand on a taskbar is
//! the app opening a window instead, which ends the wait. A popup window
//! (no caption, a popup, owned or a tool window) showing from the icon's
//! process, an adopted one, or any process while awaited is followed too.
//! The menu then lasts while the foreground stays within those processes,
//! and is over when the foreground moves to another process's window, to an
//! app's captioned window, or back to the face, or once every followed popup
//! has stayed hidden for a short grace (a popup that hides and shows again as
//! it resizes is not its end).

// -- Std Imports --
use std::time::{Duration, Instant};

/// How long every followed popup must stay hidden before the menu is over.
pub(crate) const HIDDEN_GRACE: Duration = Duration::from_millis(150);

/// What a top-level window looks like, as its styles say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WindowLook {
    /// Both caption bits, the border and the dialog frame.
    pub(crate) captioned: bool,
    /// It has a title, whatever it says.
    pub(crate) titled: bool,
    /// `WS_EX_APPWINDOW`: it asks for a taskbar button.
    pub(crate) app_window: bool,
    pub(crate) popup: bool,
    pub(crate) owned: bool,
    pub(crate) tool: bool,
    pub(crate) topmost: bool,
}

impl WindowLook {
    /// Whether the window is an app's own window: a titled caption on a
    /// window that could stand on a taskbar.
    pub(crate) fn is_app_window(self) -> bool {
        self.captioned && self.titled && (self.app_window || (!self.owned && !self.tool))
    }

    /// Whether the window reads as a menu rather than an app's window.
    pub(crate) fn is_menu_like(self) -> bool {
        !self.is_app_window() && (self.popup || self.owned || self.tool)
    }
}

/// Where the face stands among the windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FaceOrder {
    /// Above everything, as a face does when nothing is held.
    Topmost,
    /// Where it is: placed again without any change of order.
    Keep,
    /// Just under this window, an app's menu that is not top-most.
    Below(isize),
}

impl FaceOrder {
    /// The order a placement takes when the window is already `up`: placed
    /// again where it is, never rising over a hover card or an app's popup
    /// shown over it since.
    pub(crate) fn placed(self, up: bool) -> FaceOrder {
        match self {
            FaceOrder::Topmost if up => FaceOrder::Keep,
            order => order,
        }
    }
}

/// The menu an app draws itself, followed for one hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PopupTrack {
    /// The icon's own process, and those adopted while the menu was awaited.
    processes: Vec<u32>,
    /// Each popup showing, and whether it is top-most.
    showing: Vec<(isize, bool)>,
    /// A popup showed, or the foreground was adopted.
    seen: bool,
    ended: bool,
    /// When the last followed popup hid.
    emptied: Option<Instant>,
}

impl PopupTrack {
    /// Follow the menu of the icon owned by `owner`.
    pub(crate) fn new(owner: u32) -> PopupTrack {
        PopupTrack {
            processes: vec![owner],
            ..PopupTrack::default()
        }
    }

    /// The processes followed: the icon's and those adopted.
    pub(crate) fn processes(&self) -> &[u32] {
        &self.processes
    }

    /// Whether the menu showed, or the foreground went to it.
    pub(crate) fn seen(&self) -> bool {
        self.seen
    }

    /// Whether the menu is over at `now`.
    pub(crate) fn ended(&self, now: Instant) -> bool {
        self.ended || self.emptied.is_some_and(|at| now.saturating_duration_since(at) >= HIDDEN_GRACE)
    }

    /// When the popups' grace runs out, while every one is hidden.
    pub(crate) fn grace_ends(&self) -> Option<Instant> {
        self.emptied.map(|at| at + HIDDEN_GRACE)
    }

    fn adopt(&mut self, process: u32) {
        if !self.processes.contains(&process) {
            self.processes.push(process);
        }
    }

    /// `window` of `process` showed, looking as `look`; `awaiting` says no
    /// menu has shown yet.
    pub(crate) fn shown(&mut self, (window, process): (isize, u32), look: WindowLook, awaiting: bool) {
        let known = self.processes.contains(&process);
        if look.is_menu_like() && (known || awaiting) {
            self.adopt(process);
            self.showing.retain(|(shown, _)| *shown != window);
            self.showing.push((window, look.topmost));
            self.seen = true;
            self.emptied = None;
        } else if known && look.is_app_window() {
            // The app opened a window, not a menu.
            self.ended = true;
        }
    }

    /// `window` hid or went at `now`: once no popup shows for the grace,
    /// the menu is over.
    pub(crate) fn hidden(&mut self, window: isize, now: Instant) {
        let before = self.showing.len();
        self.showing.retain(|(shown, _)| *shown != window);
        if before != self.showing.len() && self.showing.is_empty() {
            self.emptied = Some(now);
        }
    }

    /// The foreground moved to `window` of `process`, looking as `look`
    /// when it shows, one of Hexway's own when `ours`.
    pub(crate) fn foreground(&mut self, (window, process): (isize, u32), look: Option<WindowLook>, ours: bool, awaiting: bool) {
        if self.showing.iter().any(|(shown, _)| *shown == window) {
            return;
        }
        let app_window = look.is_some_and(WindowLook::is_app_window);
        if awaiting {
            if ours {
                return;
            }
            if app_window {
                // The app opened a window, not a menu.
                self.ended = true;
                return;
            }
            // The menu's process took the foreground: the menu shows.
            self.adopt(process);
            self.seen = true;
            if let Some(look) = look.filter(|look| look.is_menu_like()) {
                self.shown((window, process), look, true);
            }
            return;
        }
        // The menu keeps the foreground within its processes; anything else
        // taking it, the face included, ends it.
        if ours || app_window || !self.processes.contains(&process) {
            self.ended = true;
        }
    }

    /// Where the face stands at `now` while this menu holds it: under a
    /// popup that is not top-most, else where it is.
    pub(crate) fn order(&self, now: Instant) -> FaceOrder {
        match self.showing.iter().find(|(_, topmost)| !topmost) {
            Some((window, _)) if !self.ended(now) => FaceOrder::Below(*window),
            _ => FaceOrder::Keep,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FaceOrder, HIDDEN_GRACE, PopupTrack, WindowLook};
    use std::time::{Duration, Instant};

    const OWNER: u32 = 40;
    const HELPER: u32 = 61;
    const POPUP: WindowLook = WindowLook {
        captioned: false,
        titled: false,
        app_window: false,
        popup: true,
        owned: false,
        tool: false,
        topmost: false,
    };
    const WINDOW: WindowLook = WindowLook { captioned: true, titled: true, popup: false, ..POPUP };

    #[test]
    fn only_a_titled_caption_that_could_stand_on_a_taskbar_is_an_app_window() {
        assert!(WINDOW.is_app_window() && !WINDOW.is_menu_like());
        assert!(POPUP.is_menu_like());
        assert!(WindowLook { tool: true, ..WindowLook::default() }.is_menu_like());
        let untitled = WindowLook { titled: false, popup: true, ..WINDOW };
        assert!(!untitled.is_app_window() && untitled.is_menu_like(), "a CEF popup with caption bits and no title");
        let owned = WindowLook { owned: true, ..WINDOW };
        assert!(!owned.is_app_window() && owned.is_menu_like(), "an owned captioned popup");
        assert!(WindowLook { app_window: true, owned: true, ..WINDOW }.is_app_window(), "asks for a taskbar button");
        assert!(!WindowLook::default().is_menu_like(), "a plain overlapped window is neither");
    }

    #[test]
    fn a_window_already_up_is_placed_again_where_it_is_and_a_hold_s_order_stands() {
        assert_eq!(FaceOrder::Topmost.placed(false), FaceOrder::Topmost, "it rises as it comes up");
        assert_eq!(FaceOrder::Topmost.placed(true), FaceOrder::Keep, "a card shown over it stays over it");
        assert_eq!(FaceOrder::Keep.placed(false), FaceOrder::Keep);
        assert_eq!(FaceOrder::Below(7).placed(true), FaceOrder::Below(7), "under the app's menu");
    }

    #[test]
    fn the_foreground_taken_while_awaited_counts_as_the_menu_and_adopts_its_process() {
        let mut track = PopupTrack::new(OWNER);
        track.foreground((3, HELPER), None, false, true);
        assert!(track.seen(), "Steam's helper took the foreground: the menu shows");
        assert_eq!(track.processes(), [OWNER, HELPER]);
        let mut ours = PopupTrack::new(OWNER);
        ours.foreground((9, 1), None, true, true);
        assert!(!ours.seen() && !ours.ended(Instant::now()), "the face itself is nothing");
        let mut opened = PopupTrack::new(OWNER);
        opened.foreground((4, OWNER), Some(WINDOW), false, true);
        assert!(opened.ended(Instant::now()), "the app opened a window");
    }

    #[test]
    fn the_menu_lasts_while_the_foreground_stays_within_its_processes() {
        let now = Instant::now();
        let mut track = PopupTrack::new(OWNER);
        track.foreground((3, HELPER), None, false, true);
        track.foreground((5, OWNER), None, false, false);
        track.foreground((6, HELPER), Some(POPUP), false, false);
        assert!(!track.ended(now), "the icon's process and the adopted helper");
    }

    #[test]
    fn the_foreground_going_to_another_process_an_app_window_or_the_face_ends_the_menu() {
        let now = Instant::now();
        let seen = || {
            let mut track = PopupTrack::new(OWNER);
            track.foreground((3, HELPER), None, false, true);
            track
        };
        let mut elsewhere = seen();
        elsewhere.foreground((5, 77), None, false, false);
        assert!(elsewhere.ended(now), "an unrelated process");
        let mut chosen = seen();
        chosen.foreground((4, OWNER), Some(WINDOW), false, false);
        assert!(chosen.ended(now), "the app's window came forward");
        let mut back = seen();
        back.foreground((9, 1), None, true, false);
        assert!(back.ended(now), "back to the face");
    }

    #[test]
    fn a_popup_that_hides_and_shows_again_within_the_grace_is_no_end() {
        let start = Instant::now();
        let mut track = PopupTrack::new(OWNER);
        track.shown((7, HELPER), POPUP, true);
        track.hidden(7, start);
        assert!(!track.ended(start + HIDDEN_GRACE - Duration::from_millis(1)), "within the grace");
        assert_eq!(track.grace_ends(), Some(start + HIDDEN_GRACE));
        track.shown((7, HELPER), POPUP, false);
        assert!(!track.ended(start + HIDDEN_GRACE * 4), "it came back");
        track.shown((8, HELPER), POPUP, false);
        track.hidden(8, start);
        assert!(!track.ended(start + HIDDEN_GRACE * 4), "a submenu went, the menu stays");
        track.hidden(7, start);
        assert!(track.ended(start + HIDDEN_GRACE), "every popup stayed hidden");
    }

    #[test]
    fn a_captioned_window_from_the_app_ends_it_and_another_app_s_windows_are_ignored() {
        let now = Instant::now();
        let mut opened = PopupTrack::new(OWNER);
        opened.shown((7, OWNER), WINDOW, true);
        assert!(opened.ended(now));
        let mut stray = PopupTrack::new(OWNER);
        stray.shown((7, 55), WINDOW, true);
        assert!(!stray.ended(now), "not the app's window");
        stray.shown((8, 56), POPUP, true);
        stray.shown((9, 57), POPUP, false);
        assert_eq!(stray.processes(), [OWNER, 56], "once a menu showed, another app's popups do not count");
    }

    #[test]
    fn the_face_stands_under_a_popup_that_is_not_top_most_and_keeps_its_place_otherwise() {
        let now = Instant::now();
        let mut track = PopupTrack::new(OWNER);
        assert_eq!(track.order(now), FaceOrder::Keep, "awaiting: never re-raised");
        track.shown((7, OWNER), WindowLook { topmost: true, ..POPUP }, true);
        assert_eq!(track.order(now), FaceOrder::Keep, "a top-most menu is above it already");
        track.shown((8, OWNER), POPUP, false);
        assert_eq!(track.order(now), FaceOrder::Below(8));
        track.hidden(8, now);
        track.hidden(7, now);
        assert_eq!(track.order(now + HIDDEN_GRACE), FaceOrder::Keep);
    }
}
