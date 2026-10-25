//! The hidden icons' face while an app's menu for one of its icons is up. A
//! right-click or the menu key on an icon in the face hands the gesture to
//! the app and keeps the face open: the app takes the foreground to show its
//! menu, and that loss of activation leaves the face where it is while the
//! menu is awaited or shows. Once the menu ends, however it ended (an item
//! chosen, Esc, a click outside), the face closes as Windows' own overflow
//! does: the app holds the foreground then, and a face without the focus
//! would swallow clicks and never hear Esc. An app that shows no menu within
//! the wait (one that opens a window) closes the face too, and no hold
//! outlasts its ceiling, so the face is never left open without the focus.

// -- Std Imports --
use std::time::{Duration, Instant};

/// How long the face waits for an app's menu to show.
pub(crate) const MENU_WAIT: Duration = Duration::from_millis(1500);
/// The longest the face is held open for a menu, should its end never come.
pub(crate) const MOST_HELD: Duration = Duration::from_secs(60);

/// What an app's menu did, as the menu events report it.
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
}

/// Whether the face stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuHold {
    Holds,
    Ends,
}

/// One menu asked of an app from the face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaceMenu {
    asked: Instant,
    /// Menus and submenus showing now.
    popups: u32,
    /// The menu mode began, so only its end ends the menu.
    mode: bool,
    shown: bool,
    ended: bool,
}

impl FaceMenu {
    /// A menu asked at `now`.
    pub(crate) fn new(now: Instant) -> FaceMenu {
        FaceMenu {
            asked: now,
            popups: 0,
            mode: false,
            shown: false,
            ended: false,
        }
    }

    /// Follow what the app's menu did.
    pub(crate) fn follow(&mut self, signal: MenuSignal) {
        match signal {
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
        let showing = self.shown && !self.ended;
        if self.ended || waited >= MOST_HELD || (!showing && waited >= MENU_WAIT) {
            MenuHold::Ends
        } else {
            MenuHold::Holds
        }
    }

    /// When the hold must be looked at again: the wait for the menu while it
    /// is awaited, else the ceiling.
    pub(crate) fn next_look(&self) -> Instant {
        if self.shown {
            self.asked + MOST_HELD
        } else {
            self.asked + MENU_WAIT
        }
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

    /// Follow what the menu did; the verdict at `now` and when to look
    /// again, or `None` with no hold.
    pub(crate) fn follow(&mut self, signals: impl IntoIterator<Item = MenuSignal>, now: Instant) -> Option<(MenuHold, Instant)> {
        let (menu, _) = self.held.as_mut()?;
        signals.into_iter().for_each(|signal| menu.follow(signal));
        Some((menu.hold(now), menu.next_look()))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FaceMenu, FaceMenuHold, MENU_WAIT, MOST_HELD, MenuHold, MenuSignal};
    use std::time::{Duration, Instant};

    #[test]
    fn a_hold_keeps_only_the_open_face_and_ends_with_the_face() {
        let asked = Instant::now();
        let mut hold: FaceMenuHold<()> = FaceMenuHold::default();
        assert!(!hold.holds(true, asked), "no menu asked: the face closes as usual");
        hold.start(FaceMenu::new(asked), ());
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
        let mut menu = FaceMenu::new(asked);
        assert_eq!(menu.hold(asked + Duration::from_millis(100)), MenuHold::Holds, "the app took the foreground first");
        menu.follow(MenuSignal::Started);
        menu.follow(MenuSignal::PopupOpened);
        assert_eq!(menu.hold(asked + MENU_WAIT * 4), MenuHold::Holds, "a menu up for long");
        menu.follow(MenuSignal::PopupOpened);
        menu.follow(MenuSignal::PopupClosed);
        assert_eq!(menu.hold(asked + MENU_WAIT * 4), MenuHold::Holds, "a submenu went, the menu stays");
    }

    #[test]
    fn the_face_closes_when_the_menu_ends_by_a_choice_or_by_esc() {
        let asked = Instant::now();
        let mut chosen = FaceMenu::new(asked);
        chosen.follow(MenuSignal::Started);
        chosen.follow(MenuSignal::PopupOpened);
        chosen.follow(MenuSignal::PopupClosed);
        assert_eq!(chosen.hold(asked), MenuHold::Holds, "the mode is still on");
        chosen.follow(MenuSignal::Ended);
        assert_eq!(chosen.hold(asked), MenuHold::Ends);
        // Esc on a menu with no mode of its own: its one popup goes.
        let mut escaped = FaceMenu::new(asked);
        escaped.follow(MenuSignal::PopupOpened);
        assert_eq!(escaped.hold(asked), MenuHold::Holds);
        escaped.follow(MenuSignal::PopupClosed);
        assert_eq!(escaped.hold(asked), MenuHold::Ends);
    }

    #[test]
    fn no_menu_within_the_wait_or_none_ending_closes_the_face() {
        let asked = Instant::now();
        let silent = FaceMenu::new(asked);
        assert_eq!(silent.next_look(), asked + MENU_WAIT);
        assert_eq!(silent.hold(asked + MENU_WAIT), MenuHold::Ends, "an app that opened a window instead");
        let mut stuck = FaceMenu::new(asked);
        stuck.follow(MenuSignal::PopupOpened);
        assert_eq!(stuck.next_look(), asked + MOST_HELD);
        assert_eq!(stuck.hold(asked + MOST_HELD), MenuHold::Ends, "never held past the ceiling");
    }
}
