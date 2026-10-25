//! The hidden icons' face while an app's menu for one of its icons is up. A
//! right-click or the menu key on an icon in the face hands the gesture to
//! the app and keeps the face open: the app takes the foreground to show its
//! menu, and that loss of activation leaves the face where it is while the
//! menu is awaited or shows, whether Windows draws the menu (its menu events)
//! or the app draws a popup of its own (`menu_popup`). Once the menu ends,
//! however it ended (an item chosen, Esc, a click outside), the face closes
//! as Windows' own overflow does: the app holds the foreground then, and a
//! face without the focus would swallow clicks and never hear Esc. An app
//! that shows nothing within the wait, or opens a captioned window, closes
//! the face too, and no hold outlasts its ceiling, so the face is never left
//! open without the focus. While held, the face never rises above the menu.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::menu_popup::{FaceOrder, PopupTrack, WindowLook};

/// How long the face waits for an app's menu to show.
pub(crate) const MENU_WAIT: Duration = Duration::from_millis(1500);
/// The longest the face is held open for a menu, should its end never come.
pub(crate) const MOST_HELD: Duration = Duration::from_secs(60);

/// What an app's menu did, as the menu and window events report it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuSignal {
    /// The menu mode began.
    Started,
    /// A menu or a submenu showed.
    PopupOpened,
    /// A menu or a submenu went.
    PopupClosed,
    /// The menu mode ended.
    Ended,
    /// A top-level window of `process` showed, looking as `look`.
    Shown { window: isize, process: u32, look: WindowLook },
    /// A top-level window hid or went.
    Hidden { window: isize },
    /// The foreground moved to `window` of `process`, its look when it
    /// shows, one of Hexway's own when `ours`.
    Foreground { window: isize, process: u32, look: Option<WindowLook>, ours: bool },
}

/// Whether the face stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuHold {
    Holds,
    Ends,
}

/// One menu asked of an app from the face.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FaceMenu {
    asked: Instant,
    /// Windows' menus and submenus showing now.
    popups: u32,
    /// The menu mode began, so only its end ends the menu.
    mode: bool,
    shown: bool,
    ended: bool,
    /// The app's own popups.
    track: PopupTrack,
}

impl FaceMenu {
    /// A menu asked at `now` of the icon owned by the process `owner`.
    pub(crate) fn new(now: Instant, owner: u32) -> FaceMenu {
        FaceMenu {
            asked: now,
            popups: 0,
            mode: false,
            shown: false,
            ended: false,
            track: PopupTrack::new(owner),
        }
    }

    /// Whether a menu, Windows' or the app's own, showed since it was asked.
    fn seen(&self) -> bool {
        self.shown || self.track.seen()
    }

    /// Where the face stands at `now` while this menu holds it.
    pub(crate) fn order(&self, now: Instant) -> FaceOrder {
        self.track.order(now)
    }

    /// The processes the menu is followed in.
    pub(crate) fn processes(&self) -> &[u32] {
        self.track.processes()
    }

    /// Follow what the app's menu did, at `now`.
    pub(crate) fn follow(&mut self, signal: MenuSignal, now: Instant) {
        let awaiting = !self.seen();
        match signal {
            MenuSignal::Shown { window, process, look } => self.track.shown((window, process), look, awaiting),
            MenuSignal::Hidden { window } => self.track.hidden(window, now),
            MenuSignal::Foreground { window, process, look, ours } => {
                self.track.foreground((window, process), look, ours, awaiting);
            }
            MenuSignal::Started => {
                self.mode = true;
                self.shown = true;
            }
            MenuSignal::PopupOpened => {
                self.popups += 1;
                self.shown = true;
            }
            MenuSignal::PopupClosed => {
                self.popups = self.popups.saturating_sub(1);
                // A menu with no mode of its own ends with its last popup.
                if self.shown && self.popups == 0 && !self.mode {
                    self.ended = true;
                }
            }
            MenuSignal::Ended => self.ended = true,
        }
    }

    /// Whether the face stays open at `now`.
    pub(crate) fn hold(&self, now: Instant) -> MenuHold {
        let waited = now.saturating_duration_since(self.asked);
        let ended = self.ended || self.track.ended(now);
        let showing = self.seen() && !ended;
        if ended || waited >= MOST_HELD || (!showing && waited >= MENU_WAIT) {
            MenuHold::Ends
        } else {
            MenuHold::Holds
        }
    }

    /// When the hold must be looked at again: the wait for the menu while
    /// nothing showed and nothing took the foreground, the popups' grace
    /// while they are hidden, else the ceiling.
    pub(crate) fn next_look(&self) -> Instant {
        if !self.seen() {
            return self.asked + MENU_WAIT;
        }
        let ceiling = self.asked + MOST_HELD;
        self.track.grace_ends().map_or(ceiling, |grace| grace.min(ceiling))
    }
}

/// The face's hold on one menu, with what watches that menu (`W`, the
/// platform's watch), dropped with the hold.
#[derive(Debug)]
pub(crate) struct FaceMenuHold<W> {
    held: Option<(FaceMenu, W)>,
}

impl<W> Default for FaceMenuHold<W> {
    fn default() -> Self {
        FaceMenuHold { held: None }
    }
}

impl<W> FaceMenuHold<W> {
    /// Hold the face for `menu`, watched by `watch`, in place of any hold
    /// before it.
    pub(crate) fn start(&mut self, menu: FaceMenu, watch: W) {
        self.held = Some((menu, watch));
    }

    /// The hold is over, or the face closed: the watch goes with it, and a
    /// face opened later is never held for this menu.
    pub(crate) fn forget(&mut self) {
        self.held = None;
    }

    /// Whether the face, open or not (`face_open`), stays open at `now` as
    /// it loses activation.
    pub(crate) fn holds(&self, face_open: bool, now: Instant) -> bool {
        face_open && self.held.as_ref().is_some_and(|(menu, _)| menu.hold(now) == MenuHold::Holds)
    }

    /// Where the face stands at `now`: top-most when nothing holds it, else
    /// as the menu it waits on says.
    pub(crate) fn order(&self, now: Instant) -> FaceOrder {
        match &self.held {
            Some((menu, _)) if menu.hold(now) == MenuHold::Holds => menu.order(now),
            _ => FaceOrder::Topmost,
        }
    }

    /// The watch of the held menu and the processes it is followed in.
    pub(crate) fn watched(&self) -> Option<(&W, &[u32])> {
        self.held.as_ref().map(|(menu, watch)| (watch, menu.processes()))
    }

    /// Follow what the menu did, as of `now`; the verdict and when to look
    /// again, or `None` with no hold.
    pub(crate) fn follow(&mut self, signals: impl IntoIterator<Item = MenuSignal>, now: Instant) -> Option<(MenuHold, Instant)> {
        let (menu, _) = self.held.as_mut()?;
        signals.into_iter().for_each(|signal| menu.follow(signal, now));
        Some((menu.hold(now), menu.next_look()))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FaceMenu, FaceMenuHold, MENU_WAIT, MOST_HELD, MenuHold, MenuSignal};
    use crate::tray::menu_popup::{FaceOrder, HIDDEN_GRACE, WindowLook};
    use std::time::{Duration, Instant};

    const OWNER: u32 = 40;
    const POPUP: WindowLook = WindowLook {
        captioned: false,
        titled: false,
        app_window: false,
        popup: true,
        owned: false,
        tool: false,
        topmost: false,
    };

    fn shown(window: isize, look: WindowLook) -> MenuSignal {
        MenuSignal::Shown { window, process: OWNER, look }
    }

    fn foreground(window: isize, process: u32) -> MenuSignal {
        MenuSignal::Foreground { window, process, look: None, ours: false }
    }

    #[test]
    fn an_app_s_own_popup_holds_the_face_past_the_wait_until_it_hides() {
        let asked = Instant::now();
        let mut menu = FaceMenu::new(asked, OWNER);
        menu.follow(shown(7, POPUP), asked);
        assert_eq!(menu.next_look(), asked + MOST_HELD);
        assert_eq!(menu.hold(asked + MENU_WAIT * 4), MenuHold::Holds, "no menu events, still a menu");
        menu.follow(MenuSignal::Hidden { window: 7 }, asked);
        assert_eq!(menu.next_look(), asked + HIDDEN_GRACE, "looked at again once the grace is over");
        assert_eq!(menu.hold(asked + MENU_WAIT * 4), MenuHold::Ends);
    }

    #[test]
    fn a_foreground_taken_by_the_menu_s_process_holds_the_face_past_the_wait_until_it_leaves() {
        let asked = Instant::now();
        let mut menu = FaceMenu::new(asked, OWNER);
        menu.follow(foreground(3, 61), asked);
        assert_eq!(menu.next_look(), asked + MOST_HELD, "the wait for a menu is over");
        assert_eq!(menu.hold(asked + MENU_WAIT * 4), MenuHold::Holds, "Steam's helper drew it, unseen");
        menu.follow(foreground(4, OWNER), asked);
        menu.follow(foreground(5, 61), asked);
        assert_eq!(menu.hold(asked + MENU_WAIT * 4), MenuHold::Holds, "still within the menu's processes");
        menu.follow(foreground(6, 77), asked);
        assert_eq!(menu.hold(asked), MenuHold::Ends, "an unrelated app came forward");
    }

    #[test]
    fn the_foreground_moving_elsewhere_or_a_captioned_window_ends_the_hold_at_once() {
        let asked = Instant::now();
        let mut menu = FaceMenu::new(asked, OWNER);
        menu.follow(shown(7, POPUP), asked);
        menu.follow(foreground(5, 77), asked);
        assert_eq!(menu.hold(asked), MenuHold::Ends, "another app came forward");
        let mut opened = FaceMenu::new(asked, OWNER);
        let window = WindowLook { captioned: true, titled: true, ..WindowLook::default() };
        opened.follow(shown(8, window), asked);
        assert_eq!(opened.hold(asked), MenuHold::Ends, "the app opened a window, not a menu");
    }

    #[test]
    fn the_face_never_rises_above_a_held_menu_and_is_top_most_again_after() {
        let asked = Instant::now();
        let mut hold: FaceMenuHold<()> = FaceMenuHold::default();
        assert_eq!(hold.order(asked), FaceOrder::Topmost, "nothing held");
        hold.start(FaceMenu::new(asked, OWNER), ());
        assert_eq!(hold.order(asked), FaceOrder::Keep, "awaiting: placed without a change of order");
        hold.follow([shown(7, POPUP)], asked);
        assert_eq!(hold.order(asked), FaceOrder::Below(7), "under a popup that is not top-most");
        hold.follow([MenuSignal::Hidden { window: 7 }], asked);
        assert_eq!(hold.order(asked), FaceOrder::Keep, "within the grace it may show again");
        assert_eq!(hold.order(asked + HIDDEN_GRACE), FaceOrder::Topmost, "the hold is over");
        let mut silent: FaceMenuHold<()> = FaceMenuHold::default();
        silent.start(FaceMenu::new(asked, OWNER), ());
        assert_eq!(silent.order(asked + MENU_WAIT), FaceOrder::Topmost, "nothing appeared in time");
    }

    #[test]
    fn a_hold_keeps_only_the_open_face_and_ends_with_the_face() {
        let asked = Instant::now();
        let mut hold: FaceMenuHold<()> = FaceMenuHold::default();
        assert!(!hold.holds(true, asked), "no menu asked: the face closes as usual");
        hold.start(FaceMenu::new(asked, OWNER), ());
        assert!(hold.holds(true, asked), "awaiting the app's menu");
        assert!(!hold.holds(false, asked), "a face that closed holds nothing");
        assert_eq!(hold.follow([MenuSignal::PopupOpened], asked), Some((MenuHold::Holds, asked + MOST_HELD)));
        hold.forget();
        assert!(!hold.holds(true, asked), "a face opened again is never held for the old menu");
        assert_eq!(hold.follow([MenuSignal::Ended], asked), None);
    }

    #[test]
    fn the_face_stays_while_the_menu_is_awaited_and_while_it_shows() {
        let asked = Instant::now();
        let mut menu = FaceMenu::new(asked, OWNER);
        assert_eq!(menu.hold(asked + Duration::from_millis(100)), MenuHold::Holds, "the app took the foreground first");
        menu.follow(MenuSignal::Started, asked);
        menu.follow(MenuSignal::PopupOpened, asked);
        assert_eq!(menu.hold(asked + MENU_WAIT * 4), MenuHold::Holds, "a menu up for long");
        menu.follow(MenuSignal::PopupOpened, asked);
        menu.follow(MenuSignal::PopupClosed, asked);
        assert_eq!(menu.hold(asked + MENU_WAIT * 4), MenuHold::Holds, "a submenu went, the menu stays");
    }

    #[test]
    fn the_face_closes_when_the_menu_ends_by_a_choice_or_by_esc() {
        let asked = Instant::now();
        let mut chosen = FaceMenu::new(asked, OWNER);
        chosen.follow(MenuSignal::Started, asked);
        chosen.follow(MenuSignal::PopupOpened, asked);
        chosen.follow(MenuSignal::PopupClosed, asked);
        assert_eq!(chosen.hold(asked), MenuHold::Holds, "the mode is still on");
        chosen.follow(MenuSignal::Ended, asked);
        assert_eq!(chosen.hold(asked), MenuHold::Ends);
        // Esc on a menu with no mode of its own: its one popup goes.
        let mut escaped = FaceMenu::new(asked, OWNER);
        escaped.follow(MenuSignal::PopupOpened, asked);
        assert_eq!(escaped.hold(asked), MenuHold::Holds);
        escaped.follow(MenuSignal::PopupClosed, asked);
        assert_eq!(escaped.hold(asked), MenuHold::Ends);
    }

    #[test]
    fn no_menu_within_the_wait_or_none_ending_closes_the_face() {
        let asked = Instant::now();
        let silent = FaceMenu::new(asked, OWNER);
        assert_eq!(silent.next_look(), asked + MENU_WAIT);
        assert_eq!(silent.hold(asked + MENU_WAIT), MenuHold::Ends, "an app that opened a window instead");
        let mut stuck = FaceMenu::new(asked, OWNER);
        stuck.follow(MenuSignal::PopupOpened, asked);
        assert_eq!(stuck.next_look(), asked + MOST_HELD);
        assert_eq!(stuck.hold(asked + MOST_HELD), MenuHold::Ends, "never held past the ceiling");
    }
}
